; This fork's part of the installer (bundle.windows.nsis.installerHooks). See src/shell_identity.rs.

; Windows caches the icon it once read from an exe and is not told when the exe is replaced: after an
; update the taskbar can go on showing the old icon, or a blank one read while the file was missing.
!macro NSIS_HOOK_POSTINSTALL
  ${RefreshShellIcons}
!macroend
