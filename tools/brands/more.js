// Devices Battery Hub reads with a driver of their own, said the way its table says the others.
// The parsers and lists are still Battery Hub's (MIT); only the conversation around them is put into steps here.
// Beyond the table's own words: no `pids` means every product of that maker, no `vendorId` every maker, `layout` names
// collections that must be there as well, `brand` is put before what the device calls itself, a step's `to` is the
// collection its request goes to when that is not the one that answers, and via 'input' asks for an input report.
const Module = require('module');
const fs = require('fs');
const path = require('path');

module.exports = (dir) => {
  const inside = (file, ...names) => { // a driver's own names, exported or not
    const at = path.join(dir, `${file}.js`);
    const m = new Module(at, module);
    m.filename = at;
    m.paths = module.paths;
    m._compile(`${fs.readFileSync(at, 'utf8')}\nmodule.exports = { ${names.join(', ')} };`, at);
    return m.exports;
  };
  const OFFLINE = { offline: true };
  const zeros = (bytes, length) => bytes.concat(new Array(length - bytes.length).fill(0));
  const on = (usagePage, usage) => ({ usagePage, ...(usage !== undefined && { usage }) });
  const mouse = (brand, vendorId, productIds, channel, steps, extra = {}) => ({ name: `${brand} mouse`, brand, kind: 'mouse', vendorId, productIds, channel: [].concat(channel), steps, ...extra });
  const keyboard = (...a) => { const d = mouse(...a); return { ...d, name: `${d.brand} keyboard`, kind: 'keyboard' }; };
  const headset = (name, ...a) => ({ ...mouse('', ...a), name, brand: undefined, kind: 'headset' });
  const pad = (name, ...a) => ({ ...headset(name, ...a), kind: 'controller' });
  const listen = (parse, timeoutMs = 3000) => ({ via: 'listen', parse, timeoutMs });
  // A step for when the ones before found no level.
  const orElse = (request, step) => ({ ...step, optional: true, request: (r = {}) => (r.capacity ? null : request) });
  const list = [];

  { // Attack Shark, Delux, Inphic and others on Xenta receivers: the level is broadcast every few seconds.
    const { parseFrame, PRODUCTS } = inside('beken', 'parseFrame', 'PRODUCTS');
    list.push(mouse('', 0x1d57, [...PRODUCTS], [on(0x0a), { maker: true }], [listen((f, pid, r) => {
      const now = parseFrame(f, pid);
      // One 100 % alone may only mean that the link came up; the G3 Pro speaks too rarely to wait for another.
      if (!now || now.capacity !== 100 || now.charging || f[1] === 0x0e || r._full) return now;
      r._full = true;
      return null;
    }, 5500)]));
  }
  { // YJX receivers: MCHOSE, NACODEX, VGN and more.
    const y = inside('yjx', 'REQUEST', 'F0_REQUEST', 'VGN_REQUEST', 'parseReply', 'parseStatus', 'MCHOSE_G3V2', 'MCHOSE_A7E_CABLES', 'VGN_YJX');
    const at = on(0xff01, 0x10);
    const level = { request: y.REQUEST, parse: y.parseReply };
    const online = { request: zeros([0x00, 0x55, 0xed], 65), optional: true, timeoutMs: 800, parse: (f) => { const s = y.parseStatus(f); return s === null ? null : s ? {} : OFFLINE; } };
    const numbered = { fallbackSteps: [{ request: y.F0_REQUEST, parse: y.parseReply }], fallbackOnRefusal: true };
    const vgn = { fallbackSteps: [{ request: y.VGN_REQUEST, parse: y.parseReply }], fallbackOnRefusal: true };
    list.push(mouse('MCHOSE', 0x3837, [...y.MCHOSE_G3V2], at, [online, level], numbered));
    list.push(mouse('MCHOSE', 0x3837, [...y.MCHOSE_A7E_CABLES], at, [level], numbered));
    list.push(mouse('', 0x3837, [0x4042], at, [level], vgn), mouse('VGN', 0x391d, [...y.VGN_YJX], at, [level], vgn));
    for (const v of [0xa8a4, 0xa8a5, 0xa8a6, 0x249a]) list.push(mouse('', v, undefined, at, [level], numbered));
  }
  { // LAMZU, WLmouse, Glorious, Attack Shark R5 to R8 and MCHOSE A5.
    const s = inside('sinowealth', 'request', 'parseReply', 'GLORIOUS_MODELS');
    const main = [{ usagePage: 0xffff, interface: 2 }, on(0xffff)];
    const wired = s.GLORIOUS_MODELS.map((m) => m[0]);
    const ask = (vendor) => [{ via: 'feature', request: s.request(), reportId: 0, length: 65, wait: 50, tries: 6,
      parse: (f, pid) => s.parseReply(f, vendor === 0x258a && wired.includes(pid), vendor) }];
    list.push(mouse('Attack Shark', 0x373e, [0x0047, 0x0046, 0x0022, 0x0021, 0x003b, 0x003a, 0x0050, 0x0051], [...main, { maker: true }], ask(0x373e)));
    list.push(mouse('Glorious', 0x258a, s.GLORIOUS_MODELS.flat(), [{ interface: 2 }, ...main], ask(0x258a)));
    list.push(mouse('WLmouse', 0x36a7, undefined, main, ask(0x36a7)));
    for (const [v, brand] of [[0x373e, 'LAMZU'], [0x37b0, 'LAMZU'], [0x2023, 'MCHOSE']]) list.push(mouse(brand, v, undefined, main, ask(v), { layout: [on(0xffa0), on(0xffff)] }));
  }
  { // CHERRY's fast wireless keyboards.
    const c = inside('cherry', 'parseOnline', 'parseBattery', 'ONLINE_REQUEST', 'BATTERY_9A_REQUEST', 'BATTERY_1A_REQUEST');
    const told = (parse) => (f) => { const r = parse(f); return r && r.unsupported ? {} : r; };
    const level = [{ request: c.BATTERY_9A_REQUEST, parse: told(c.parseBattery(0x9a)), timeoutMs: 2000 }, orElse(c.BATTERY_1A_REQUEST, { parse: told(c.parseBattery(0x1a)) })];
    const online = { request: c.ONLINE_REQUEST, optional: true, parse: (f) => { const r = c.parseOnline(f); return r && (r.unsupported || r.online ? {} : OFFLINE); } };
    list.push(keyboard('CHERRY', 0x046a, [0x0142], on(0xff1c, 0x92), level), keyboard('CHERRY', 0x046a, [0x0144], on(0xff1c, 0x92), [online, ...level]));
  }
  { // Rapoo: the mouse sends its level when it likes, or when its receiver is asked to pass things on.
    const r = inside('rapoo', 'parseStatus', 'UNLOCK', 'PRODUCTS', 'LISTEN_ONLY', 'STATUS_ON_CONTROL');
    const only = [...r.LISTEN_ONLY];
    const asked = [...r.PRODUCTS].filter((p) => !r.LISTEN_ONLY.has(p));
    list.push(mouse('Rapoo', 0x24ae, asked, on(0xff00, 0x02), [{ to: on(0xff00, 0x0e), request: r.UNLOCK, againMs: 1000, timeoutMs: 6000, parse: r.parseStatus }]));
    list.push(mouse('Rapoo', 0x24ae, only.filter((p) => !r.STATUS_ON_CONTROL.has(p)), on(0xff00, 0x02), [listen(r.parseStatus, 8000)]));
    list.push(mouse('Rapoo', 0x24ae, only.filter((p) => r.STATUS_ON_CONTROL.has(p)), [on(0xff00, 0x02), on(0xff00, 0x0e)], [listen(r.parseStatus, 8000)]));
  }
  { // MCHOSE's own mice and a headset.
    const m = inside('mchose-mouse', 'request', 'parseReply', 'PRODUCT_IDS');
    const h = inside('mchose', 'parseFrame');
    const steps = [{ via: 'feature', request: m.request(), reportId: 0x11, length: 21, wait: 30, tries: 6, parse: m.parseReply }];
    const at = [on(0xff01), on(0xff0b)];
    list.push(mouse('MCHOSE', 0x3837, [...m.PRODUCT_IDS], at, steps), mouse('MCHOSE', 0x5253, undefined, at, steps));
    list.push(mouse('MCHOSE', 0x41e4, [0x1101, 0x1102], at, steps), mouse('MCHOSE', 0x0bda, [0x4762], at, steps));
    list.push(headset('MCHOSE headset', 0x3837, [0x600a], { maker: true }, [listen((f) => { const r = h.parseFrame(f); return r && { capacity: r.capacity, charging: r.charging }; }, 4000)]));
  }
  { // Mice on ByteCore chips.
    const b = inside('bytech', 'REQUEST', 'parseReply');
    const steps = [{ via: 'feature', request: b.REQUEST, reportId: 3, length: 64, wait: 90, tries: 10, parse: b.parseReply }];
    list.push(mouse('MCHOSE', 0x41e4, [0x1001, 0x1003, 0x1204], on(0xff00, 0x01), steps), mouse('', 0x372e, undefined, on(0xff00, 0x01), steps, { layout: [on(0xff06)] }));
  }
  { // Darmoshark.
    const d = inside('darmoshark', 'frame', 'parseReply');
    const ask = (command, parse) => ({ via: 'feature', request: d.frame(command), reportId: 0x51, length: 21, wait: 80, tries: 8, parse });
    list.push(mouse('Darmoshark', 0x248a, [0xff30, 0xff31], on(0x8c, 0x01), [{ ...ask(0x03, (f) => (f[0] === 0x51 && f[1] === 0x03 ? {} : null)), optional: true }, ask(0x06, (f) => d.parseReply(f, true))]));
    list.push(mouse('Darmoshark', 0x248a, [0xff10, 0xff12, 0xff18], on(0x8c, 0x01), [ask(0x06, (f) => d.parseReply(f, false))]));
  }
  { // BenQ ZOWIE.
    const z = inside('zowie', 'REQUEST', 'millivoltsOf', 'readingOf');
    const steps = (cable) => [{ to: on(0xff03), request: z.REQUEST, parse: (f) => { const mv = z.millivoltsOf(f); return mv === null ? null : z.readingOf(mv, cable); } }];
    list.push(mouse('ZOWIE', 0x04a5, [0x800a, 0x8008], on(0xff04), steps(false), { layout: [on(0xff03)] }), mouse('ZOWIE', 0x04a5, [0x800d], on(0xff04), steps(true), { layout: [on(0xff03)] }));
  }
  { // Glorious on PixArt chips, MSI GM41 and Cosmic Byte only ever tell by themselves.
    const g = inside('glorious-v2', 'parsePush', 'PRODUCTS');
    const m = inside('msi-gm41', 'parseFrame');
    const c = inside('cosmic-byte', 'parsePush', 'parsePixart');
    list.push(mouse('Glorious', 0x093a, [...g.PRODUCTS], on(0xff00, 0xff00), [listen((f) => g.parsePush(f))]));
    list.push({ ...mouse('MSI', 0x0db0, [0x0d4c, 0x0d4b], on(0xff10, 0x06), [listen(m.parseFrame, 4000)]), name: 'MSI Clutch GM41 Wireless' });
    list.push(mouse('Cosmic Byte', 0x248a, [0x5b4a], on(0xff05, 0x01), [listen((f) => c.parsePush(f))]));
    for (const [pid, product] of [[0x522c, /^lunacy another one\b|^incott\b|^sc900 pro$|^sc900pro$/i], [0x622c, /^sc900 pro$|^sc900pro$/i]]) list.push(mouse('', 0x093a, [pid], on(0xff05, 0x01), [listen(c.parsePixart)], { product }));
  }
  { // Receivers of many mice and keyboards that use GearHub.
    const g = inside('gearhub', 'REQUEST', 'parseReply', 'OTHER_DONGLES', 'KEYBOARD_DONGLES');
    const steps = (kind) => {
      const one = { via: 'feature', reportId: 0, length: 65, wait: 15, tries: 3, parse: (f) => g.parseReply(f, kind) };
      return [{ ...one, request: g.REQUEST, optional: true }, orElse(g.REQUEST, one), orElse(g.REQUEST, { ...one, wait: 40 })];
    };
    const at = on(0xffff, 0x02);
    const by = {};
    for (const id of g.OTHER_DONGLES) { const [v, p] = id.split(':'); const k = `${v}:${g.KEYBOARD_DONGLES.has(id) ? 'keyboard' : 'mouse'}`; (by[k] ??= []).push(parseInt(p, 16)); }
    const BRANDS = { '0db0': 'MSI', '145f': 'Trust', '391d': 'VGN', '046a': 'CHERRY', '14a5': 'iRocks' };
    for (const [k, pids] of Object.entries(by)) { const [v, kind] = k.split(':'); list.push((kind === 'mouse' ? mouse : keyboard)(BRANDS[v] || '', parseInt(v, 16), pids, at, steps(kind))); }
    list.push(keyboard('', 0x3151, undefined, at, steps('keyboard'), { layout: [on(0xffff, 0x01)], product: /keyboard|kb\b/i }), mouse('', 0x3151, undefined, at, steps('mouse'), { layout: [on(0xffff, 0x01)] }));
  }
  { // A4Tech Bloody.
    const b = inside('bloody', 'REQUESTS', 'parseStatus');
    const ask = { via: 'feature-input', to: on(0xff02, 0x01), timeoutMs: 1500, againMs: 700, parse: b.parseStatus };
    list.push(mouse('Bloody', 0x1956, undefined, on(0xff01, 0x01), [{ ...ask, request: b.REQUESTS[0], optional: true }, orElse(b.REQUESTS[1], ask)], { layout: [on(0xff02, 0x01)] }));
  }
  { // Turtle Beach mice. The receiver is told before and after, so the last step always runs.
    const t = inside('turtle-beach', 'packet', 'bodyOf', 'parseBattery');
    const ask = (command, payload, target, parse) => ({ via: 'feature', request: t.packet(command, payload, target), reportId: 3, length: 64, wait: 50, tries: 1, optional: true, parse });
    const level = (target) => [ask(0x82, [0x40, 0, 0, 0, 0, 0, 0, 10, 0, 0], target, (f) => { t.bodyOf(f, 0x82); return {}; }),
      ask(0x82, zeros([0x81], 58), target, (f) => t.parseBattery(t.bodyOf(f, 0x82)))];
    for (const [pid, name, target] of [[0x5004, 'Burst II Air', 1], [0x5012, 'Pure Air', 1], [0x5002, 'Burst II Air', 0], [0x5010, 'Pure Air', 0]]) {
      list.push({ ...mouse('', 0x10f5, [pid], on(0xff00, 0x01), target ? [ask(0x80, [], 1, () => ({})), ...level(1), ask(0x81, [], 1, () => ({}))] : level(0)), brand: undefined, name: `Turtle Beach ${name}` });
    }
  }
  { // CORSAIR K63 Wireless.
    const { parseBattery } = inside('corsair-nxp', 'parseBattery');
    const ask = { to: [on(0xffc2, 0x04), on(0xffc2, 0x03)], timeoutMs: 1500, parse: parseBattery };
    list.push({ ...keyboard('', 0x1b1c, [0x1b50], on(0xffc2, 0x03), [{ ...ask, request: zeros([0x00, 0x0e, 0x50], 65), optional: true }, orElse([0x0e, 0x50], ask)]), brand: undefined, name: 'Corsair K63 Wireless' });
  }
  { // ASUS receivers that hold a mouse, a keyboard or both.
    const r = inside('rog-omni', 'MOUSE', 'KEYBOARD', 'parseMouse', 'parseKeyboard', 'ASLEEP');
    const told = (parse) => (f) => { const a = parse(f); return a === r.ASLEEP ? {} : a; };
    const m = orElse(r.MOUSE.request, { parse: told(r.parseMouse), timeoutMs: 1000 });
    const k = orElse(r.KEYBOARD.request, { parse: told(r.parseKeyboard), timeoutMs: 1000 });
    list.push(mouse('ASUS ROG', 0x0b05, [0x1ad0, 0x1d54], [on(0xff01), on(0xff00)], [m, k], { stepsOn: { 0xff01: [m], 0xff00: [k] } }));
    list.push(mouse('ASUS ROG', 0x0b05, [0x1ace], [{ path: r.MOUSE.path }, { path: r.KEYBOARD.path }, { maker: true }], [m, k]));
  }
  { // Mice on HS6209 receivers: Delux, Trust, Inphic and more.
    const { parseFrame, STATUS, PRODUCTS } = inside('hs6209', 'parseFrame', 'STATUS', 'PRODUCTS');
    const steps = [{ request: STATUS, againMs: 500, timeoutMs: 2000, parse: (f) => { const r = parseFrame(f); return !r || r.capacity ? r : r.link === 0 ? OFFLINE : null; } }];
    for (const [v, pids] of PRODUCTS) list.push(mouse(v === 0x145f ? 'Trust' : '', v, [...pids], on(0xffb5, 0x01), steps));
  }
  { // HyperX headsets paired straight to a base: first which place is taken, then its level.
    const h = inside('hyperx-instant-pair', 'parseSlots', 'parseBattery', 'batteryCommand');
    const first = on(0xff90, 0xff00);
    list.push(headset('HyperX Cloud III S or Flight 2 Wireless', 0x03f0, [0x01bf, 0x01c5], [first, on(0xffa0, 0xff00)], [
      { to: first, request: zeros([0x70, 0x02], 64), timeoutMs: 1000, parse: (f) => { const s = h.parseSlots(f); return s === null ? OFFLINE : s && { _slot: s.slot }; } },
      { to: first, request: (r) => zeros([0x50, h.batteryCommand(r._slot || 1)], 64), timeoutMs: 1000, parse: (f, pid, r) => h.parseBattery(f, r._slot) },
    ]));
  }
  { // Sony PULSE 3D, INZONE headsets and buds, and ELECOM's trackball.
    const p = inside('pulse3d', 'remember');
    const i = inside('inzone', 'request', 'parseReply', 'parseHeadset');
    const e = inside('elecom', 'parseReport');
    const pulse = [{ via: 'input', reportId: 0xb0, length: 8, tries: 3, parse: (f) => { const s = p.remember(null, f); return s && (s.connected ? { capacity: s.capacity, charging: s.charging } : OFFLINE); } }];
    list.push(headset('Sony PULSE 3D', 0x054c, [0x0d5e], on(0xff01, 0x20), pulse), headset('Sony PULSE 3D', 0x12ba, [0x0035, 0x0050], on(0xff01, 0x20), pulse));
    const ask = i.request(0x4000);
    list.push(headset('Sony INZONE H9 II or H5', 0x054c, [0x0ebf, 0x0fa8], [on(0xff04, 0x01), on(0xff04, 0x02)], [{ request: ask, timeoutMs: 1000, silentIsOff: false, parse: (f) => { const r = i.parseHeadset(f, 0x4000); return r && r.off ? OFFLINE : r; } }]));
    list.push(headset('Sony INZONE Buds', 0x054c, [0x0ec2], on(0xff04, 0x01), [{ request: ask, timeoutMs: 1000, parse: (f) => {
      const r = i.parseReply(f, 0x4000);
      if (!r) return null;
      const worn = [r.left, r.right].filter((v) => v !== null);
      return worn.length ? { capacity: Math.min(...worn), charging: false } : OFFLINE;
    } }]));
    list.push({ ...mouse('ELECOM', 0x056e, [0x00e5], on(0x0c, 0x01), [{ via: 'input', reportId: 3, length: 8, tries: 2, parse: e.parseReport }]) });
  }
  { // Audeze Maxwell and headsets built like it. The answer comes in pieces.
    const a = inside('audeze', 'PRODUCTS', 'buildRequest', 'parseReports');
    const at = [on(0xff13, 0x01), { maker: true }];
    const steps = [{ via: 'input', request: a.buildRequest(), reportId: 0x07, length: 62, wait: 50, tries: 40, parse: (f, pid, r) => {
      if (!(f[1] > 0)) return null;
      r._heard = (r._heard || []).concat([f]);
      const said = a.parseReports(r._heard);
      return said && (said.off ? OFFLINE : { capacity: said.capacity });
    } }];
    for (const [v, name] of [[0x3329, 'Audeze Maxwell'], [0x34f0, 'Audeze Maxwell 2'], [0x10f5, 'Turtle Beach Stealth 600']]) list.push(headset(name, v, [...a.PRODUCTS.get(v)], at, steps));
    list.push(headset('Alienware wireless headset', 0x413c, [0xa529], at, steps));
  }
  { // Logitech and ASTRO A50: ask where the battery is, then for its level.
    const l = inside('logitech-f2', 'request', 'replyTo', 'parseBattery', 'BATTERY_FEATURE');
    const steps = [
      { request: l.request(0, 0, l.BATTERY_FEATURE), timeoutMs: 1000, parse: (f) => { const r = l.replyTo(f, 0, 0); return r && (r.error || !r.data[0] ? OFFLINE : { _at: r.data[0] }); } },
      { request: (r) => l.request(r._at || 1, 0), timeoutMs: 1000, parse: (f, pid, r) => { const a = l.replyTo(f, r._at, 0); return a && ((!a.error && l.parseBattery(a.data)) || OFFLINE); } },
    ];
    list.push(headset('Logitech G PRO X 2', 0x046d, [0x0ad8], on(0xff03, 0x01), steps), headset('ASTRO wireless headset', 0x9886, [0x0062, 0x0050, 0x004f], on(0xff03, 0x01), steps));
  }
  { // Controllers.
    const n = inside('nintendo', 'PRODUCTS', 'request', 'parseReport');
    const stick = [on(0x01, 0x05), on(0x01, 0x04)];
    const by = {};
    for (const id of n.PRODUCTS) { const [v, p] = id.split(':').map((x) => parseInt(x, 16)); (by[v] ??= []).push(p); }
    for (const [v, pids] of Object.entries(by)) list.push(pad('Nintendo Switch controller', Number(v), pids, stick, [{ request: n.request(), parse: n.parseReport, timeoutMs: 1000 }]));
    const c = inside('controllers', 'FLYDIGI_PIDS', 'flydigiRequest', 'parseFlydigi', 'parseFlydigiDock', 'EIGHTBITDO_PIDS', 'parseUltimate3C', 'parseRetro87', 'BEITONG_ZEUS', 'parseZeus', 'parseLegionGo', 'parse8BitDo',
      'DEVICE_TYPE_REQUEST', 'ULTIMATE2_REQUEST', 'parseDeviceType', 'parseUltimate2', 'parseSteam2015', 'parseSteam2026', 'parseShield', 'parseShieldCharger', 'parseLuna', 'parseSInput', 'SINPUT', 'GAMESIR_C2', 'GAMESIR_G7', 'parseGameSirC2', 'parseGameSirG7', 'isEmptyGameSir', 'GAMESIR_HEARTBEAT');
    const vendor = on(0xffa0, 0x01);
    for (const pid of c.FLYDIGI_PIDS) {
      const [one, two] = c.flydigiRequest(pid);
      const ask = { timeoutMs: 700, againMs: 500, parse: c.parseFlydigi };
      list.push(pad('Flydigi controller', 0x37d7, [pid], vendor, [{ ...ask, request: one, optional: true }, orElse(two, ask)]));
    }
    list.push(pad('Flydigi controller', 0x37d7, [0x6001], vendor, [listen(c.parseFlydigiDock)]));
    list.push(pad('8BitDo Ultimate 3C', 0x2dc8, [0x2069], vendor, [{ request: [0x81, 0x85, 0xc0], againMs: 500, parse: c.parseUltimate3C }]));
    list.push({ ...pad('8BitDo Retro keyboard', 0x2dc8, [0x202e, 0x2028], vendor, [{ request: [0x81, 0x04, 0x0a], againMs: 500, parse: c.parseRetro87 }]), kind: 'keyboard' });
    list.push(pad('8BitDo controller', 0x2dc8, [...c.EIGHTBITDO_PIDS], stick, [listen(c.parse8BitDo, 1500)]));
    list.push(pad('8BitDo Ultimate 2', 0x2dc8, [0x310b], on(0xff7a, 0x01), [
      { request: c.DEVICE_TYPE_REQUEST, againMs: 500, parse: (f) => { const r = c.parseDeviceType(f); return r && (r.type === 0x6013 ? {} : OFFLINE); } }, { request: c.ULTIMATE2_REQUEST, againMs: 500, parse: c.parseUltimate2 }]));
    list.push(pad('Betop Zeus controller', 0x20bc, [...c.BEITONG_ZEUS], on(0xff00, 0x02), [listen(c.parseZeus)]));
    list.push(pad('Legion Go controllers', 0x17ef, [0x61eb, 0x61ec, 0x61ed, 0x61ee], on(0xffa0, 0x03), [listen(c.parseLegionGo)]));
    list.push(pad('Steam Controller', 0x28de, [0x1142], on(0xff00), [listen(c.parseSteam2015)]));
    list.push(pad('Steam Controller', 0x28de, [0x1302, 0x1303, 0x1304, 0x1305], [{ maker: true }, ...stick], [listen(c.parseSteam2026)]));
    list.push(pad('NVIDIA SHIELD controller', 0x0955, [0x7210, 0x7214], stick, [{ request: [0x04, 0x07, 0x01], againMs: 700, parse: c.parseShield }, { request: [0x04, 0x3a, 0x02], timeoutMs: 700, optional: true, parse: c.parseShieldCharger }]));
    list.push(pad('Amazon Luna Controller', 0x0171, [0x0419], stick, [listen(c.parseLuna, 2000)]));
    const s = {};
    for (const id of c.SINPUT) { const [v, p] = id.split(':').map((x) => parseInt(x, 16)); (s[v] ??= []).push(p); }
    for (const [v, pids] of Object.entries(s)) list.push({ ...pad('Wireless controller', Number(v), pids, stick, [listen(c.parseSInput, 1500)]), brand: '' });
    const sir = (parse) => [{ request: c.GAMESIR_HEARTBEAT, againMs: 700, timeoutMs: 2000, parse: (f) => (c.isEmptyGameSir(f) ? OFFLINE : parse(f)) }];
    const at = [on(0xfff0, 0x40), on(0xfff0)];
    list.push(pad('GameSir Cyclone', 0x3537, [0x0575], at, sir(c.parseGameSirC2), { product: /cyclone/i }));
    list.push(pad('GameSir Cyclone', 0x3537, [...c.GAMESIR_C2].filter((p) => p !== 0x0575), at, sir(c.parseGameSirC2)), pad('GameSir G7', 0x3537, [...c.GAMESIR_G7], at, sir(c.parseGameSirG7)));
  }
  { // Akko, MonsGeek, Lenovo, HAVIT and everyone else on Telink's keyboard collection. Last, because any maker will do.
    const a = inside('akko', 'REQUEST', 'REQUEST_SUMMED', 'REQUEST_SHORT', 'REQUEST_CHERRY', 'REQUEST_HAVIT', 'LENOVO_FORMS', 'parseReply', 'parseHavit');
    const at = on(0xff1c, 0x92);
    const typed = /keyboard|kbd/i;
    // A keyboard hears only some of the questions, so it is asked often.
    const often = (request) => [{ request, againMs: 150, timeoutMs: 3500, parse: (f) => { const r = a.parseReply(f); return r && r.refused ? null : r; } }];
    const forms = (l, last) => l.map((request) => orElse(request, { timeoutMs: 1200, parse: (f) => { const r = a.parseReply(f); return r && (r.refused || (r.offline && !last)) ? {} : r; } }));
    list.push(keyboard('CHERRY', 0x046a, undefined, at, often(a.REQUEST_CHERRY), { product: typed }), mouse('CHERRY', 0x046a, undefined, at, forms([a.REQUEST_CHERRY, a.REQUEST_SUMMED], true)));
    list.push(mouse('Lenovo', 0x17ef, [0x6198, 0x6197], at, forms(a.LENOVO_FORMS, true)));
    list.push(keyboard('', undefined, undefined, at, often(a.REQUEST), { product: typed, except: [0x24ae, 0x388d] }));
    const havit = orElse(a.REQUEST_HAVIT, { timeoutMs: 1500, parse: (f) => { const r = a.parseHavit(f); return r && r.offline ? {} : r; } });
    list.push(mouse('HAVIT', 0x320f, [0x2261, 0x222e], at, [havit, ...forms([a.REQUEST, a.REQUEST_SUMMED, a.REQUEST_SHORT], false)]));
    list.push(mouse('', 0x320f, undefined, at, forms([a.REQUEST, a.REQUEST_SUMMED, a.REQUEST_SHORT], false)));
    list.push(mouse('', undefined, undefined, at, forms([a.REQUEST, a.REQUEST_SUMMED], true), { except: [0x24ae, 0x388d] }));
  }
  return list;
};
