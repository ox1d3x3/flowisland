"""Where the pages of the settings window are in its list: middle of each, from the top of what the window shows."""
_all = [("General", 0), ("Themes", 1), ("Island", 1), ("Behaviour", 1), ("Alerts", 2), ("Calendar", 2), ("Apps", 2), ("Quiet hours", 2), ("Sound", 3), ("Batteries", 3), ("Search and keys", 3), ("Advanced", 4), ("Updates", 4)]
TABS = {name: 74 + 34 * i + 23 * group for i, (name, group) in enumerate(_all)}
