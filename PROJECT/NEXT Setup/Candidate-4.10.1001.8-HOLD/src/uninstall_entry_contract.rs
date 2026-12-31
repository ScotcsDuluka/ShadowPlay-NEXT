 //! Setup/Launcher entry defaults only. Uninstall implementation and four
 //! explicit modes belong to Astra; never launch/remove anything here.
 #[derive(Clone,Copy,Debug,PartialEq,Eq)]
 pub(crate) enum Entry{Launcher,ControlPanel}
 pub(crate) const fn entry_default(entry:Entry)->&'static str{
 match entry{Entry::Launcher=>"build-only",Entry::ControlPanel=>"full-keep-data"}
 }
 // Default selection is presentation only and is NEVER authorization.
 // The future native uninstaller must require an explicit mode confirmation.
 #[cfg(test)]mod tests{
 use super::*;
 #[test]fn route_defaults_are_not_shared(){assert_eq!(entry_default(Entry::Launcher),"build-only");assert_eq!(entry_default(Entry::ControlPanel),"full-keep-data")}
 }
