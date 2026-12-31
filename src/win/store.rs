//! The little that is needed of `Windows.ApplicationModel.Store.Preview.InstallControl`, which the
//! windows crate leaves out: what the Microsoft Store is installing, for every program to see.
use std::ffi::c_void;
use windows::core::{imp, GUID, HRESULT, HSTRING, IInspectable, IInspectable_Vtbl, IUnknown, Interface, Result, RuntimeName, RuntimeType};
use windows::Foundation::Collections::IVectorView;

type Out = unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> HRESULT;

macro_rules! class {
    ($class:ident, $vtbl:ident, $iid:literal, $name:literal, { $($method:ident: $kind:ty),* }) => {
        #[repr(transparent)]
        #[derive(Clone, Debug, PartialEq, Eq)]
        pub struct $class(IUnknown);
        #[repr(C)]
        #[allow(non_snake_case)]
        pub struct $vtbl { base: IInspectable_Vtbl, $($method: $kind),* }
        unsafe impl Interface for $class {
            type Vtable = $vtbl;
            const IID: GUID = GUID::from_u128($iid);
            const INSPECTABLE: bool = true;
        }
        impl RuntimeName for $class {
            const NAME: &'static str = $name;
        }
    };
}

// Only the first methods of each, in Windows' order.
class!(AppInstallManager, ManagerVtbl, 0x9353e170_8441_4b45_bd72_7c2fa925beee, "Windows.ApplicationModel.Store.Preview.InstallControl.AppInstallManager", { items: Out });
class!(AppInstallItem, ItemVtbl, 0x49d3dfab_168a_4cbf_a93a_9e448c82737d, "Windows.ApplicationModel.Store.Preview.InstallControl.AppInstallItem", {
    product: Out, family: Out, kind: unsafe extern "system" fn(*mut c_void, *mut i32) -> HRESULT, by_user: unsafe extern "system" fn(*mut c_void, *mut bool) -> HRESULT, status: Out
});
class!(AppInstallStatus, StatusVtbl, 0x936dccfa_2450_4126_88b1_6127a644dd5c, "Windows.ApplicationModel.Store.Preview.InstallControl.AppInstallStatus", {
    state: unsafe extern "system" fn(*mut c_void, *mut i32) -> HRESULT, size: unsafe extern "system" fn(*mut c_void, *mut u64) -> HRESULT,
    got: unsafe extern "system" fn(*mut c_void, *mut u64) -> HRESULT, percent: unsafe extern "system" fn(*mut c_void, *mut f64) -> HRESULT
});

// Lists of a kind of item have an id of their own, worked out from this.
impl RuntimeType for AppInstallItem {
    const SIGNATURE: imp::ConstBuffer = imp::ConstBuffer::from_slice(b"rc(Windows.ApplicationModel.Store.Preview.InstallControl.AppInstallItem;{49d3dfab-168a-4cbf-a93a-9e448c82737d})");
}

pub struct Install {
    pub product: String,
    pub family: String,
    pub state: i32,
    /// 0 to 100.
    pub percent: f64,
}

/// `AppInstallState`, as far as it matters here.
pub const COMPLETED: i32 = 6;
pub const CANCELED: i32 = 7;
pub const ERROR: i32 = 9;

pub struct Store(AppInstallManager);

impl Store {
    pub fn open() -> Result<Self> {
        let f = imp::load_factory::<AppInstallManager, imp::IGenericFactory>()?;
        let made: IInspectable = f.ActivateInstance()?;
        Ok(Self(made.cast()?))
    }

    pub fn list(&self) -> Result<Vec<Install>> {
        let all: IVectorView<AppInstallItem> = unsafe {
            let mut p = std::ptr::null_mut();
            (self.0.vtable().items)(self.0.as_raw(), &mut p).ok()?;
            imp::from_abi(p)?
        };
        Ok((&all).into_iter().filter_map(|i| one(&i).ok()).collect())
    }
}

fn one(i: &AppInstallItem) -> Result<Install> {
    unsafe {
        let v = i.vtable();
        let words = |f: Out| -> Result<String> {
            let mut s = HSTRING::new();
            f(i.as_raw(), &mut s as *mut HSTRING as _).ok()?;
            Ok(s.to_string_lossy())
        };
        let mut p = std::ptr::null_mut();
        (v.status)(i.as_raw(), &mut p).ok()?;
        let s: AppInstallStatus = imp::from_abi(p)?;
        let (mut state, mut percent) = (0, 0.0);
        (s.vtable().state)(s.as_raw(), &mut state).ok()?;
        (s.vtable().percent)(s.as_raw(), &mut percent).ok()?;
        Ok(Install { product: words(v.product)?, family: words(v.family)?, state, percent })
    }
}
