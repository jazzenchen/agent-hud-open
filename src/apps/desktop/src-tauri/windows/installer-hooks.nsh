; Tauri NSIS installer hooks (bundle.windows.nsis.installerHooks).
;
; An agent such as Codex or DeepSeek Harness keeps Agent HUD's helpers
; running after the app quits: its `Agent HUD.exe --mcp` relay, the MCP
; helper and the engine; the ACP helper ends a few seconds after the app.
; An update then could not write their files (Open #146). Before the files
; are copied, stop those that run from this install's folder, then move
; aside any helper still held (a running program can be renamed, not
; replaced), so the new one is always written. A running main app is left
; to the installer's own check that follows, which asks before closing it.
; With no main app running, its program is moved aside too: that check tries
; to close whatever has the file open and stops the install when it cannot.
; A Windows service (Inventory and Compatibility Appraisal) opens newly
; installed programs for a moment, and no user can close it. If the install
; stops after that, the moved programs are put back, so a failed update
; never leaves the old install without them.

!macro AGENT_HUD_MOVE_ASIDE NAME
  Delete "$INSTDIR\${NAME}.old"
  IfFileExists "$INSTDIR\${NAME}" 0 +2
    Rename "$INSTDIR\${NAME}" "$INSTDIR\${NAME}.old"
!macroend

!macro AGENT_HUD_PUT_BACK NAME
  IfFileExists "$INSTDIR\${NAME}" +3 0
  IfFileExists "$INSTDIR\${NAME}.old" 0 +2
    Rename "$INSTDIR\${NAME}.old" "$INSTDIR\${NAME}"
!macroend

; A program that something opened without letting it be renamed: up to 10
; seconds for it to let go. After that the installer's own check decides.
!macro AGENT_HUD_MOVE_ASIDE_WAITING NAME
  ${If} ${FileExists} "$INSTDIR\${NAME}"
    Delete "$INSTDIR\${NAME}.old"
    StrCpy $1 0
    ${Do}
      ClearErrors
      Rename "$INSTDIR\${NAME}" "$INSTDIR\${NAME}.old"
      ${IfNot} ${Errors}
        ${ExitDo}
      ${EndIf}
      Sleep 500
      IntOp $1 $1 + 1
    ${LoopUntil} $1 >= 20
    ClearErrors
  ${EndIf}
!macroend

!macro AGENT_HUD_DELETE_MOVED
  Delete "$INSTDIR\Agent HUD.exe.old"
  Delete "$INSTDIR\agent-hud-engine.exe.old"
  Delete "$INSTDIR\agent-hud-mcp.exe.old"
  Delete "$INSTDIR\agent-hud-acp.exe.old"
!macroend

; Stops this install's helpers and relays. Answers (on the stack) 0 only when no
; main app runs from the folder.
!macro AGENT_HUD_STOP_HELPERS
  ; Only processes run from this folder: other installs and test builds keep
  ; running. The installer is 32-bit, so processes are matched through WMI,
  ; which gives a 64-bit process's path where Get-Process does not. The
  ; folder goes through the environment, so no character in it can break
  ; the command.
  System::Call 'Kernel32::SetEnvironmentVariable(t "AGENT_HUD_INSTALL_DIR", t "$INSTDIR")'
  nsExec::Exec `"$SYSDIR\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -NonInteractive -ExecutionPolicy Bypass -Command "$$ErrorActionPreference = 'Stop'; $$d = [IO.Path]::GetFullPath($$env:AGENT_HUD_INSTALL_DIR).TrimEnd('\') + '\'; $$own = { Get-CimInstance Win32_Process | Where-Object { $$_.ExecutablePath -and $$_.ExecutablePath.StartsWith($$d, [StringComparison]::OrdinalIgnoreCase) } }; & $$own | Where-Object { $$_.Name -in 'agent-hud-engine.exe','agent-hud-mcp.exe','agent-hud-acp.exe' -or ($$_.Name -eq 'Agent HUD.exe' -and $$_.CommandLine -match '--mcp') } | ForEach-Object { Stop-Process -Id $$_.ProcessId -Force -ErrorAction SilentlyContinue }; if (& $$own | Where-Object { $$_.Name -eq 'Agent HUD.exe' -and $$_.CommandLine -notmatch '--mcp' }) { exit 1 }; exit 0"`
!macroend

!macro NSIS_HOOK_PREINSTALL
  ; A failed earlier update may have left them moved aside.
  !insertmacro AGENT_HUD_PUT_BACK "Agent HUD.exe"
  !insertmacro AGENT_HUD_PUT_BACK "agent-hud-engine.exe"
  !insertmacro AGENT_HUD_PUT_BACK "agent-hud-mcp.exe"
  !insertmacro AGENT_HUD_PUT_BACK "agent-hud-acp.exe"
  !insertmacro AGENT_HUD_STOP_HELPERS
  Pop $0
  Sleep 500
  !insertmacro AGENT_HUD_MOVE_ASIDE "agent-hud-engine.exe"
  !insertmacro AGENT_HUD_MOVE_ASIDE "agent-hud-mcp.exe"
  !insertmacro AGENT_HUD_MOVE_ASIDE "agent-hud-acp.exe"
  ${If} $0 == "0"
    !insertmacro AGENT_HUD_MOVE_ASIDE_WAITING "Agent HUD.exe"
  ${EndIf}
  ; An agent may have started its relay again between the stop and the moves:
  ; it would keep running the old programs, and they could not be deleted.
  ; With the programs moved aside, none can start now.
  !insertmacro AGENT_HUD_STOP_HELPERS
  Pop $1
!macroend

!macro NSIS_HOOK_POSTINSTALL
  !insertmacro AGENT_HUD_DELETE_MOVED
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  !insertmacro AGENT_HUD_DELETE_MOVED
  RMDir "$INSTDIR"
  ; "Delete the application data": the data lives in ~/.agenthud since 0.7.0
  ; (an MSIX-packaged client sees AppData redirected), where Tauri's own
  ; removal of $LOCALAPPDATA\<identifier> does not reach. The folders
  ; earlier builds used there are junctions now; RMDir without /r takes
  ; only the junction. Tasks started with no project (sessions) stay: they
  ; are the user's work.
  ${If} $DeleteAppDataCheckboxState = 1
  ${AndIf} $UpdateMode <> 1
    RMDir /r "$PROFILE\.agenthud\data"
    RMDir /r "$PROFILE\.agenthud\lock"
    RMDir /r "$PROFILE\.agenthud\tmp"
    RMDir "$LOCALAPPDATA\app.agenthud.windows"
    RMDir "$LOCALAPPDATA\app.agenthud"
    RMDir "$PROFILE\.agenthud"
  ${EndIf}
!macroend

; Tauri's template defines no .onInstFailed, so the hooks can.
Function .onInstFailed
  !insertmacro AGENT_HUD_PUT_BACK "Agent HUD.exe"
  !insertmacro AGENT_HUD_PUT_BACK "agent-hud-engine.exe"
  !insertmacro AGENT_HUD_PUT_BACK "agent-hud-mcp.exe"
  !insertmacro AGENT_HUD_PUT_BACK "agent-hud-acp.exe"
FunctionEnd
