; D2RHub zh-TW: installer language selection.
;
; Tauri's template remembers the installer language in
; HKCU\Software\<manufacturer>\D2RHub "Installer Language", and the stock MUI
; macro skips the language dialog whenever that value exists. A machine that
; once ran the official Simplified Chinese installer therefore reused Simplified
; Chinese silently. This hook is included before the template defines its pages,
; so it replaces the macro the template's .onInit inserts:
;   - the dialog is always shown (except for silent installs);
;   - Traditional Chinese is preselected instead of Simplified Chinese, whether
;     that came from the registry or from the system default;
;   - Simplified Chinese and English stay selectable.
!define MUI_LANGDLL_WINDOWTITLE "安裝程式語言 Installer Language"
!define MUI_LANGDLL_INFO "請選擇安裝程式的語言。 Please select a language."

!macroundef MUI_LANGDLL_DISPLAY
!macro MUI_LANGDLL_DISPLAY
  !insertmacro MUI_LANGDLL_VARIABLES

  !ifdef MUI_LANGDLL_REGISTRY_VARIABLES
    ReadRegStr $mui.LangDLL.RegistryLanguage "${MUI_LANGDLL_REGISTRY_ROOT}" "${MUI_LANGDLL_REGISTRY_KEY}" "${MUI_LANGDLL_REGISTRY_VALUENAME}"
    ${If} $mui.LangDLL.RegistryLanguage != ""
      StrCpy $LANGUAGE $mui.LangDLL.RegistryLanguage
    ${EndIf}
  !endif

  ${If} $LANGUAGE == ${LANG_SIMPCHINESE}
    StrCpy $LANGUAGE ${LANG_TRADCHINESE}
  ${EndIf}

  ${IfNot} ${Silent}
    LangDLL::LangDialog "${MUI_LANGDLL_WINDOWTITLE}" "${MUI_LANGDLL_INFO}" AC ${MUI_LANGDLL_LANGUAGES_CP} ""
    Pop $LANGUAGE
    ${If} $LANGUAGE == "cancel"
      Abort
    ${EndIf}
  ${EndIf}
!macroend
