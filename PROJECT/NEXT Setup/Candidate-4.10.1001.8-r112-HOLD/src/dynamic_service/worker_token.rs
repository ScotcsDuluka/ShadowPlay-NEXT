// Read-only proof for the optional restricted desktop worker. This is NOT a
// grant, launcher, elevation path, or substitute for signed image/owner/session
// and supervisor provenance. Until those are wired, no production path consumes it.
use std::{io,mem::{offset_of,size_of},ptr};
use windows_sys::Win32::{
    Foundation::{HANDLE,LUID},
    Security::{GetTokenInformation, GetLengthSid, IsValidSid, IsWellKnownSid,
        GetSidSubAuthorityCount, LookupPrivilegeValueW,
        TOKEN_GROUPS,TOKEN_PRIVILEGES,TOKEN_MANDATORY_LABEL,SID_AND_ATTRIBUTES,LUID_AND_ATTRIBUTES,
        TOKEN_INFORMATION_CLASS,TokenGroups,TokenPrivileges,TokenIntegrityLevel,TokenHasRestrictions,TokenMandatoryPolicy,WinMediumLabelSid,
        WinBuiltinAdministratorsSid,WinBuiltinAccountOperatorsSid,WinBuiltinBackupOperatorsSid,
        WinBuiltinPowerUsersSid,WinBuiltinPrintOperatorsSid,WinBuiltinSystemOperatorsSid,
        WinBuiltinReplicatorSid,WinBuiltinHyperVAdminsSid,WinBuiltinNetworkConfigurationOperatorsSid},
};
type R<T>=Result<T,Box<dyn std::error::Error>>;
fn fail(s:&str)->Box<dyn std::error::Error>{io::Error::other(s).into()}
struct Info{words:Vec<usize>,len:usize}
impl Info{
    fn read(token:HANDLE,kind:TOKEN_INFORMATION_CLASS)->R<Self>{
        let mut len=0u32;
        unsafe{GetTokenInformation(token,kind,ptr::null_mut(),0,&mut len);}
        if len==0||len>1024*1024{return Err(fail("Invalid token data size"))}
        let mut words=vec![0usize;(len as usize).div_ceil(size_of::<usize>())];
        let mut actual=len;
        if unsafe{GetTokenInformation(token,kind,words.as_mut_ptr().cast(),len,&mut actual)}==0{return Err(io::Error::last_os_error().into())}
        if actual==0||actual>len{return Err(fail("Token data changed"))}
        Ok(Self{words,len:actual as usize})
    }
    fn base(&self)->*const u8{self.words.as_ptr().cast()}
    fn array<T>(&self,offset:usize,count:usize)->R<&[T]>{
        let end=offset.checked_add(count.checked_mul(size_of::<T>()).ok_or("Token array overflow")?).ok_or("Token array overflow")?;
        if end>self.len || (self.base() as usize+offset)%std::mem::align_of::<T>()!=0{return Err(fail("Malformed token array"))}
        Ok(unsafe{std::slice::from_raw_parts(self.base().add(offset).cast(),count)})
    }
    fn one<T>(&self)->R<&T>{Ok(&self.array::<T>(0,1)?[0])}
    fn sid(&self,sid:*mut core::ffi::c_void)->R<()>{
        let start=self.base() as usize;let end=start.checked_add(self.len).ok_or("Token SID overflow")?;let p=sid as usize;
        if p<start||p.checked_add(8).is_none_or(|n|n>end){return Err(fail("Token SID outside response"))}
        let count=unsafe{*GetSidSubAuthorityCount(sid)} as usize;
        if p.checked_add(8+count*4).is_none_or(|n|n>end)||unsafe{IsValidSid(sid)}==0{return Err(fail("Malformed token SID"))}
        let len=unsafe{GetLengthSid(sid)} as usize;
        if p.checked_add(len).is_none_or(|n|n>end){return Err(fail("Truncated token SID"))}
        Ok(())
    }
}
#[derive(Debug,Clone,Copy)]
pub(super) struct Profile{
    pub medium_integrity:bool,
    pub admin_deny_only:bool,
    pub sensitive_groups_disabled:bool,
    pub only_traverse_privilege:bool,
    pub token_filtered:bool, pub mandatory_no_write_up:bool,
}
impl Profile{
    pub(super) fn constrained(&self)->bool{
        self.medium_integrity&&self.admin_deny_only&&self.sensitive_groups_disabled&&self.only_traverse_privilege&&self.token_filtered&&self.mandatory_no_write_up
    }
}
// Does not check owner/session/process image or parent. The caller must prove
// all of those separately, including an authenticated fixed supervisor.
pub(super) fn observe(token:HANDLE)->R<Profile>{
    let integrity=Info::read(token,TokenIntegrityLevel)?;
    let sid=integrity.one::<TOKEN_MANDATORY_LABEL>()?.Label.Sid;integrity.sid(sid)?;
    let count=unsafe{*GetSidSubAuthorityCount(sid)} as u32;
    if count!=1{return Err(fail("Unexpected integrity SID"))}
    let medium=unsafe{IsWellKnownSid(sid,WinMediumLabelSid)}!=0;
    let groups=Info::read(token,TokenGroups)?;
    let count=*groups.one::<u32>()? as usize;
    let rows=groups.array::<SID_AND_ATTRIBUTES>(offset_of!(TOKEN_GROUPS,Groups),count)?;
    let mut admin=false;let mut bad_group=false;
    for row in rows{
        groups.sid(row.Sid)?;
        let admin_sid=unsafe{IsWellKnownSid(row.Sid,WinBuiltinAdministratorsSid)}!=0;
        let enabled=row.Attributes&4!=0;
        let deny_only=row.Attributes&16!=0;
        if admin_sid {if admin||enabled||!deny_only{return Err(fail("Unrestricted administrator group"))}admin=true;}
        if enabled&&[
            WinBuiltinAccountOperatorsSid,WinBuiltinBackupOperatorsSid,WinBuiltinPowerUsersSid,
            WinBuiltinPrintOperatorsSid,WinBuiltinSystemOperatorsSid,WinBuiltinReplicatorSid,
            WinBuiltinHyperVAdminsSid,WinBuiltinNetworkConfigurationOperatorsSid
        ].into_iter().any(|g|unsafe{IsWellKnownSid(row.Sid,g)}!=0){bad_group=true;}
    }
    let privileges=Info::read(token,TokenPrivileges)?;
    let count=*privileges.one::<u32>()? as usize;
    let rows=privileges.array::<LUID_AND_ATTRIBUTES>(offset_of!(TOKEN_PRIVILEGES,Privileges),count)?;
    let mut traverse=LUID::default();
    let name:Vec<u16>="SeChangeNotifyPrivilege".encode_utf16().chain(Some(0)).collect();
    if unsafe{LookupPrivilegeValueW(ptr::null(),name.as_ptr(),&mut traverse)}==0{return Err(io::Error::last_os_error().into())}
    // Reject even present-but-disabled extra privileges; a process could enable them later.
    let only=rows.len()==1&&rows[0].Luid.LowPart==traverse.LowPart&&rows[0].Luid.HighPart==traverse.HighPart&&rows[0].Attributes&2!=0;
    let restriction=Info::read(token,TokenHasRestrictions)?;
    // Windows versions can return BOOLEAN (1 byte) rather than DWORD.
    let flag=match restriction.len {1=>*restriction.one::<u8>()? as u32,4=>*restriction.one::<u32>()?,_=>return Err(fail("Unexpected restriction flag length"))};
    if flag>1{return Err(fail("Unexpected restriction flag"))}
    let filtered=flag==1;
    let no_write_up=*Info::read(token,TokenMandatoryPolicy)?.one::<u32>()?&1!=0;
    Ok(Profile{medium_integrity:medium,admin_deny_only:admin,sensitive_groups_disabled:!bad_group,only_traverse_privilege:only,token_filtered:filtered,mandatory_no_write_up:no_write_up})
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn requires_every_reduction(){
        let p=Profile{medium_integrity:true,admin_deny_only:true,sensitive_groups_disabled:true,only_traverse_privilege:true,token_filtered:true,mandatory_no_write_up:true};
        assert!(p.constrained());
        for i in 0..6{let mut denied=p;match i{0=>denied.medium_integrity=false,1=>denied.admin_deny_only=false,2=>denied.sensitive_groups_disabled=false,3=>denied.only_traverse_privilege=false,4=>denied.token_filtered=false,_=>denied.mandatory_no_write_up=false}assert!(!denied.constrained());}
    }
    #[test]fn actual_current_token_observation_only(){
        use windows_sys::Win32::{System::Threading::{OpenProcessToken,GetCurrentProcess},Security::TOKEN_QUERY};
        use std::os::windows::io::{OwnedHandle,FromRawHandle,AsRawHandle};
        let mut h=ptr::null_mut();
        assert_ne!(unsafe{OpenProcessToken(GetCurrentProcess(),TOKEN_QUERY,&mut h)},0);
        let token=unsafe{OwnedHandle::from_raw_handle(h)};
        // An ordinary full or split token is not our optional restricted worker.
        let observed=observe(token.as_raw_handle());
        match observed {
            Ok(profile)=>assert!(!profile.constrained()),
            Err(e) if e.to_string()=="Unrestricted administrator group"=>{},
            Err(e)=>panic!("Unexpected observation failure: {e}"),
        }
    }
}
