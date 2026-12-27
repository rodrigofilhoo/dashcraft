!macro NSIS_HOOK_POSTINSTALL
  WriteRegStr SHCTX "Software\Classes\Power BI report (PBIX)\DefaultIcon" "" "$\"$INSTDIR\icons\PBIDocument.ico$\",0"
  WriteRegStr SHCTX "Software\Classes\Power BI template (PBIT)\DefaultIcon" "" "$\"$INSTDIR\icons\PBITemplate.ico$\",0"
  System::Call 'Shell32::SHChangeNotify(i 0x08000000, i 0, i 0, i 0)'
!macroend
