# Fixed legacy-prior task lane. Invoked only by verified signed Setup under
# the durable supersession authorization. No commands/paths read from CLI.
$ErrorActionPreference='Stop';$ProgressPreference='SilentlyContinue';[Console]::OutputEncoding=[Text.UTF8Encoding]::new($false)
$name='NEXT Container User';$owner=$env:NEXT_PENDING_OWNER;$worker=$env:NEXT_PENDING_WORKER;$operation=$env:NEXT_PENDING_OPERATION
function Sid([string]$x){try{return ([Security.Principal.SecurityIdentifier]::new($x)).Value}catch{return ([Security.Principal.NTAccount]::new($x)).Translate([Security.Principal.SecurityIdentifier]).Value}}
function Hash([byte[]]$b){$h=[Security.Cryptography.SHA256]::Create();try{return ([BitConverter]::ToString($h.ComputeHash($b))).Replace('-','').ToLowerInvariant()}finally{$h.Dispose()}}
function Security([string]$sddl){
 $sd=[Security.AccessControl.RawSecurityDescriptor]::new($sddl)
 $trusted=@('S-1-5-18','S-1-5-32-544',$owner)
 if(!$sd.Owner -or $trusted -notcontains $sd.Owner.Value -or $null -eq $sd.DiscretionaryAcl){throw 'Unverified prior task security'}
 $readOnly=[Convert]::ToUInt64("A01200A9",16)
 foreach($ace in $sd.DiscretionaryAcl){
  if(!($ace -is [Security.AccessControl.CommonAce]) -or $ace.IsCallback){throw 'Unsupported prior task security ACE'}
  if($ace.AceQualifier -eq [Security.AccessControl.AceQualifier]::AccessDenied){continue}
  if($ace.AceQualifier -ne [Security.AccessControl.AceQualifier]::AccessAllowed){throw 'Unsupported prior task grant'}
  if($trusted -notcontains $ace.SecurityIdentifier.Value){
    $mask=[uint64][BitConverter]::ToUInt32([BitConverter]::GetBytes([int]$ace.AccessMask),0)
    if(($mask -band ([Convert]::ToUInt64("FFFFFFFF",16) -bxor $readOnly)) -ne 0){throw 'Prior task grants foreign change rights'}
  }
 }
}
function Normalized([string]$xml,[bool]$enabled){
 $settings=[Xml.XmlReaderSettings]::new();$settings.DtdProcessing=[Xml.DtdProcessing]::Prohibit;$settings.XmlResolver=$null
 $reader=[Xml.XmlReader]::Create([IO.StringReader]::new($xml),$settings)
 try{$doc=[Xml.XmlDocument]::new();$doc.XmlResolver=$null;$doc.Load($reader)}finally{$reader.Dispose()}
 $ns=[Xml.XmlNamespaceManager]::new($doc.NameTable);$ns.AddNamespace('t','http://schemas.microsoft.com/windows/2004/02/mit/task')
 $nodes=$doc.SelectNodes('/t:Task/t:Settings/t:Enabled',$ns)
 # Scheduler may omit the default Enabled=true and materialize it on Disable.
 if($nodes.Count -gt 1 -or (!$nodes.Count -and !$enabled) -or ($nodes.Count -eq 1 -and $nodes[0].InnerText -cne $enabled.ToString().ToLowerInvariant())){throw 'Prior task enabled state differs from XML'}
 if($nodes.Count){$null=$nodes[0].ParentNode.RemoveChild($nodes[0])}
 return (Hash ([Text.Encoding]::UTF8.GetBytes($doc.OuterXml)))
}
function Read-Prior {
 $all=@(Get-ScheduledTask -TaskPath '\' -ErrorAction Stop | Where-Object TaskName -ieq $name)
 if(!$all.Count){return $null};if($all.Count -ne 1){throw 'Duplicate prior startup task'}
 $t=$all[0];$a=@($t.Actions);$tr=@($t.Triggers)
 if($a.Count -ne 1 -or $tr.Count -ne 1 -or (Sid $t.Principal.UserId) -ne $owner -or [string]$t.Principal.LogonType -ne 'Interactive' -or [string]$t.Principal.RunLevel -ne 'Limited' -or ([string]$a[0].Execute).Trim('"') -ine $worker -or $a[0].WorkingDirectory -ine [IO.Path]::GetDirectoryName($worker) -or ![string]::IsNullOrEmpty($a[0].Arguments) -or $tr[0].CimClass.CimClassName -ne 'MSFT_TaskLogonTrigger' -or (Sid $tr[0].UserId) -ne $owner -or $tr[0].Enabled -ne $true -or [string]$t.Settings.MultipleInstances -ne 'IgnoreNew' -or $t.Settings.StartWhenAvailable -ne $true -or $t.Settings.DisallowStartIfOnBatteries -ne $false -or $t.Settings.StopIfGoingOnBatteries -ne $false -or [string]$t.Settings.ExecutionTimeLimit -ne 'PT0S' -or $t.Settings.RestartCount -ne 3 -or [string]$t.Settings.RestartInterval -ne 'PT1M'){throw 'Unexpected prior direct task owner/action/settings'}
 $enabled=$t.Settings.Enabled
 if($enabled -ne $true -and $enabled -ne $false){throw 'Prior enabled state unavailable'}
 if(($enabled -and [string]$t.State -notin @('Ready','Running')) -or (!$enabled -and [string]$t.State -notin @('Disabled','Ready','Running'))){throw 'Ambiguous prior task state'}
 $svc=New-Object -ComObject 'Schedule.Service';$svc.Connect();$r=$svc.GetFolder('\').GetTask($name)
 $instances=[int]$r.GetInstances(0).Count
 if($instances -lt 0 -or $instances -gt 1){throw 'Ambiguous prior task instances'}
 if($enabled -and (([string]$t.State -eq 'Running') -ne ($instances -eq 1))){throw 'Prior scheduler instance and state disagree'}
 $security=[string]$r.GetSecurityDescriptor(7);Security $security
 $xml=Export-ScheduledTask -TaskName $name -TaskPath '\'
 $xb=[Text.Encoding]::UTF8.GetBytes($xml);$sb=[Text.Encoding]::UTF8.GetBytes($security)
 if(!$xb.Length -or $xb.Length -gt 1048576 -or !$sb.Length -or $sb.Length -gt 65536){throw 'Invalid prior registration evidence'}
 return @{enabled=[bool]$enabled;instances=$instances;xml_base64=[Convert]::ToBase64String($xb);sddl_base64=[Convert]::ToBase64String($sb);normalized_xml_sha=(Normalized $xml $enabled);xml_sha=(Hash $xb);sddl_sha=(Hash $sb)}
}
try{
 if($owner -notmatch '^S-1-5-21-\d+-\d+-\d+-\d+$' -or (Sid $owner) -ne $owner -or $worker -notmatch '^[A-Za-z]:\\' -or [IO.Path]::GetFullPath($worker) -ine $worker -or [IO.Path]::GetFileName($worker) -notin @('NEXT Container User.exe','NEXT Container User Bootstrap.exe') -or $operation -notin @('inspect','disable','remove')){throw 'Invalid prior task lane inputs'}
 $t=Read-Prior
 if($operation -eq 'inspect'){if(!$t){'null'}else{$t|ConvertTo-Json -Compress};exit 0}
 if(!$t){if($operation -eq 'remove'){'null';exit 0};throw 'Prior task disappeared'}
 if($env:NEXT_PENDING_NORMALIZED_SHA -cne $t.normalized_xml_sha -or $env:NEXT_PENDING_SD_SHA -cne $t.sddl_sha){throw 'Prior registration changed'}
 if($operation -eq 'disable'){
    if($t.enabled -and $env:NEXT_PENDING_XML_SHA -cne $t.xml_sha){throw 'Exact prior XML changed'}
    if($t.enabled){Disable-ScheduledTask -TaskName $name -TaskPath '\' -ErrorAction Stop|Out-Null}
    $after=Read-Prior
    if(!$after -or $after.enabled -or $after.normalized_xml_sha -cne $t.normalized_xml_sha -or $after.sddl_sha -cne $t.sddl_sha){throw 'Prior disable did not preserve exact registration'}
    $after|ConvertTo-Json -Compress;exit 0
 }
 if($t.enabled -or $t.instances -ne 0){throw 'Prior task is not disabled and inactive'}
 Unregister-ScheduledTask -TaskName $name -TaskPath '\' -Confirm:$false
 if(Read-Prior){throw 'Prior task not removed'}
 'null';exit 0
}catch{# Return only the fixed script line, never arbitrary account/COM text.
 [Console]::Error.WriteLine(('task-check-{0}' -f $_.InvocationInfo.ScriptLineNumber));exit 4}