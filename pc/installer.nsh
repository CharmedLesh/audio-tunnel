; Lets phones on the local network reach the app, so that Windows does not have to ask.
!macro NSIS_HOOK_POSTINSTALL
  nsExec::Exec 'netsh advfirewall firewall delete rule name="Audio Tunnel (local network)"'
  nsExec::Exec 'netsh advfirewall firewall add rule name="Audio Tunnel (local network)" dir=in action=allow program="$INSTDIR\audio-tunnel.exe" remoteip=localsubnet profile=any enable=yes'
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  nsExec::Exec 'netsh advfirewall firewall delete rule name="Audio Tunnel (local network)"'
!macroend
