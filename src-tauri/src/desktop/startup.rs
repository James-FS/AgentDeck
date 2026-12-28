use super::DesktopError;
use std::io;

pub trait Startup: Send + Sync {
    fn read(&self) -> io::Result<Option<String>>;
    fn write(&self, value: Option<&str>) -> io::Result<()>;
}

pub struct Autostart {
    backend: Option<Box<dyn Startup>>,
    command: String,
}

impl Autostart {
    pub fn system(isolated: bool) -> io::Result<Self> {
        #[cfg(windows)]
        let backend = (!isolated).then(|| Box::new(Registry) as Box<dyn Startup>);
        #[cfg(not(windows))]
        let backend = {
            let _ = isolated;
            None
        };
        let exe = std::env::current_exe()?
            .into_os_string()
            .into_string()
            .map_err(|_| io::ErrorKind::InvalidData)?;
        Ok(Self::new(backend, &exe))
    }
    fn new(backend: Option<Box<dyn Startup>>, exe: &str) -> Self {
        Self {
            backend,
            command: format!("\"{exe}\" --silent"),
        }
    }
    pub fn supported(&self) -> bool {
        self.backend.is_some()
    }
    pub fn enabled(&self) -> Result<bool, DesktopError> {
        match &self.backend {
            None => Ok(false),
            Some(b) => {
                Ok(b.read().map_err(|_| DesktopError::StartupRead)?.as_deref()
                    == Some(&self.command))
            }
        }
    }
    pub fn set(&self, enabled: bool) -> Result<(), DesktopError> {
        let b = self.backend.as_ref().ok_or(DesktopError::Unsupported)?;
        b.write(enabled.then_some(self.command.as_str()))
            .map_err(|_| DesktopError::StartupWrite)
    }
}
#[cfg(windows)]
struct Registry;
#[cfg(windows)]
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
#[cfg(windows)]
impl Startup for Registry {
    fn read(&self) -> io::Result<Option<String>> {
        use winreg::{RegKey, enums::HKEY_CURRENT_USER};
        match RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey(RUN)
            .and_then(|k| k.get_value("AgentDeck"))
        {
            Ok(s) => Ok(Some(s)),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e),
        }
    }
    fn write(&self, value: Option<&str>) -> io::Result<()> {
        use winreg::{
            RegKey,
            enums::{HKEY_CURRENT_USER, KEY_SET_VALUE},
        };
        let user = RegKey::predef(HKEY_CURRENT_USER);
        if let Some(s) = value {
            user.create_subkey_with_flags(RUN, KEY_SET_VALUE)?
                .0
                .set_value("AgentDeck", &s)
        } else {
            match user
                .open_subkey_with_flags(RUN, KEY_SET_VALUE)
                .and_then(|k| k.delete_value("AgentDeck"))
            {
                Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
                result => result,
            }
        }
    }
}
#[test]
fn mock_startup() {
    use std::sync::Mutex;
    struct Mock(Mutex<Option<String>>, bool);
    impl Startup for Mock {
        fn read(&self) -> io::Result<Option<String>> {
            if self.1 {
                return Err(io::ErrorKind::PermissionDenied.into());
            }
            Ok(self.0.lock().unwrap().clone())
        }
        fn write(&self, s: Option<&str>) -> io::Result<()> {
            if self.1 {
                return Err(io::ErrorKind::PermissionDenied.into());
            }
            *self.0.lock().unwrap() = s.map(String::from);
            Ok(())
        }
    }
    let mock = |fail| {
        Autostart::new(
            Some(Box::new(Mock(Mutex::new(None), fail))),
            r"C:\Program Files\AgentDeck.exe",
        )
    };
    let a = mock(false);
    assert_eq!(a.command, r#""C:\Program Files\AgentDeck.exe" --silent"#);
    assert!(!a.enabled().unwrap());
    a.set(true).unwrap();
    assert!(a.enabled().unwrap());
    a.set(false).unwrap();
    assert!(!a.enabled().unwrap());
    assert!(matches!(
        mock(true).set(true),
        Err(DesktopError::StartupWrite)
    ));
    assert!(matches!(
        mock(true).enabled(),
        Err(DesktopError::StartupRead)
    ));
    assert!(matches!(
        Autostart::new(None, "").set(true),
        Err(DesktopError::Unsupported)
    ));
}
