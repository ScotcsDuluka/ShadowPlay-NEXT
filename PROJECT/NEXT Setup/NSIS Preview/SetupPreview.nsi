Unicode true
!include "MUI2.nsh"
Name "ShadowPlay NEXT Setup"
Caption "ShadowPlay NEXT Setup"
OutFile "NEXT Setup NSIS Preview.exe"
RequestExecutionLevel user
InstallDir "$PROGRAMFILES64\ShadowPlay NEXT"
SetCompressor /SOLID lzma
ShowInstDetails show
AutoCloseWindow false
VIProductVersion "4.10.1001.1"
VIAddVersionKey "ProductName" "ShadowPlay NEXT Installer"
VIAddVersionKey "CompanyName" "Duluka Studios"
VIAddVersionKey "FileDescription" "ShadowPlay NEXT Setup"
VIAddVersionKey "FileVersion" "4.10.1001.1"
!define MUI_HEADERIMAGE
!define MUI_HEADERIMAGE_RIGHT
!define MUI_HEADERIMAGE_BITMAP "studio-location-logo.bmp"
!define MUI_ICON "..\setup.ico"
!define MUI_ABORTWARNING
!define MUI_WELCOMEPAGE_TITLE "Welcome to ShadowPlay NEXT Setup"
!define MUI_WELCOMEPAGE_TEXT "This wizard will guide you through the installation of ShadowPlay NEXT.$\r$\n$\r$\nIt is recommended that you close all other applications before continuing.$\r$\n$\r$\nClick Next to continue."
!define MUI_PAGE_CUSTOMFUNCTION_SHOW CleanWelcome
!insertmacro MUI_PAGE_WELCOME
!define MUI_DIRECTORYPAGE_TEXT_TOP "ShadowPlay NEXT will be installed in the following folder. Click Install to continue."
!define MUI_PAGE_CUSTOMFUNCTION_SHOW LockDirectory
!insertmacro MUI_PAGE_DIRECTORY
!define MUI_PAGE_CUSTOMFUNCTION_SHOW HideStudioLogo
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_TITLE "Completing ShadowPlay NEXT Setup"
!define MUI_FINISHPAGE_TEXT "Setup has completed.$\r$\n$\r$\nClick Finish to close Setup."
!define MUI_PAGE_CUSTOMFUNCTION_SHOW CleanFinish
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_LANGUAGE "English"
Section "ShadowPlay NEXT"
  DetailPrint "Preparing installation..."
  Sleep 300
  DetailPrint "Processing installation package..."
  Sleep 350
  DetailPrint "Finalizing setup..."
  Sleep 350
  DetailPrint "Setup complete."
SectionEnd
Function CleanWelcome
  ShowWindow $mui.WelcomePage.Image 0
  ShowWindow $mui.WelcomePage.Title 0
  ShowWindow $mui.WelcomePage.Text 0
  System::Call 'user32::GetWindowTextW(p $mui.WelcomePage.Title, w .r0, i ${NSIS_MAX_STRLEN})'
  System::Call 'user32::GetWindowTextW(p $mui.WelcomePage.Text, w .r1, i ${NSIS_MAX_STRLEN})'
  ${NSD_CreateLabel} 15u 15u 290u 30u "$0"
  Pop $2
  SendMessage $2 ${WM_SETFONT} $mui.WelcomePage.Title.Font 0
  SetCtlColors $2 "" "FFFFFF"
  ${NSD_CreateLabel} 15u 52u 290u 125u "$1"
  Pop $2
  SetCtlColors $2 "" "FFFFFF"
FunctionEnd

Function CleanFinish
  ShowWindow $mui.FinishPage.Image 0
  ShowWindow $mui.FinishPage.Title 0
  ShowWindow $mui.FinishPage.Text 0
  System::Call 'user32::GetWindowTextW(p $mui.FinishPage.Title, w .r0, i ${NSIS_MAX_STRLEN})'
  System::Call 'user32::GetWindowTextW(p $mui.FinishPage.Text, w .r1, i ${NSIS_MAX_STRLEN})'
  ${NSD_CreateLabel} 15u 15u 290u 30u "$0"
  Pop $2
  SendMessage $2 ${WM_SETFONT} $mui.FinishPage.Title.Font 0
  SetCtlColors $2 "" "FFFFFF"
  ${NSD_CreateLabel} 15u 52u 290u 125u "$1"
  Pop $2
  SetCtlColors $2 "" "FFFFFF"
FunctionEnd

Function .onInit
  StrCpy $INSTDIR "$PROGRAMFILES64\ShadowPlay NEXT"
FunctionEnd

Function LockDirectory
  ShowWindow $mui.Header.Image 1
  SendMessage $mui.DirectoryPage.Directory 0x00CF 1 0
  EnableWindow $mui.DirectoryPage.Directory 0
  EnableWindow $mui.DirectoryPage.BrowseButton 0
FunctionEnd


Function HideStudioLogo
  ShowWindow $mui.Header.Image 0
FunctionEnd


