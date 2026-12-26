; Instala apenas para o usuário atual e mantém cada versão em seu próprio diretório.
Unicode true
RequestExecutionLevel user
SetCompressor /SOLID lzma
!include "MUI2.nsh"
!include "x64.nsh"
!include "LogicLib.nsh"
!define PROGRAMA "Nexo ${VERSAO}"
!define CHAVE "Software\Microsoft\Windows\CurrentVersion\Uninstall\Nexo-${VERSAO}"
Name "${PROGRAMA}"
OutFile "..\builds\Nexo-${VERSAO}-Setup.exe"
InstallDir "$LOCALAPPDATA\Programs\Nexo\${VERSAO}"
BrandingText "Nexo"
VIProductVersion "${VERSAO}.0"
VIAddVersionKey "ProductName" "Nexo"
VIAddVersionKey "CompanyName" "André"
VIAddVersionKey "FileDescription" "Instalador do Nexo"
VIAddVersionKey "FileVersion" "${VERSAO}"
VIAddVersionKey "ProductVersion" "${VERSAO}"
VIAddVersionKey "LegalCopyright" "André"
!define MUI_ICON "..\recursos\logo\nexo.ico"
!define MUI_UNICON "..\recursos\logo\nexo.ico"
!define MUI_WELCOMEPAGE_TEXT "Instale o Nexo na sua conta do Windows. Esta versão terá sua própria biblioteca. Para trazer quadros de outra versão, use a opção de importar no menu de backup local.$\r$\n$\r$\nA instalação não altera sua associação de arquivos .nexo."
!define MUI_FINISHPAGE_RUN "$INSTDIR\Nexo.exe"
!define MUI_FINISHPAGE_RUN_NOTCHECKED
!define MUI_FINISHPAGE_RUN_TEXT "Abrir o Nexo"
!define MUI_UNCONFIRMPAGE_TEXT_TOP "O aplicativo e o atalho desta versão serão removidos. Os quadros e as preferências pessoais serão preservados."
!insertmacro MUI_PAGE_WELCOME
!define MUI_DIRECTORYPAGE_TEXT_TOP "Escolha uma pasta vazia e com permissão de escrita para o Nexo ${VERSAO}. O programa, os quadros e as preferências ficam juntos nela."
!define MUI_DIRECTORYPAGE_TEXT_DESTINATION "Pasta do Nexo"
!define MUI_PAGE_CUSTOMFUNCTION_LEAVE ConferirPasta
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "PortugueseBR"

Function .onInit
  ${IfNot} ${RunningX64}
    MessageBox MB_ICONSTOP "Esta versão exige Windows de 64 bits." /SD IDOK
    Abort
  ${EndIf}
  ; A instalação silenciosa respeita /D e usa as mesmas proteções da tela de destino.
  IfSilent 0 +2
  Call ConferirPasta
FunctionEnd

Function ConferirPasta
  ; A pasta e até o diretório pai podem ser novos. Não resolva um caminho inexistente.
  StrCmp $INSTDIR "" sem_permissao
  ReadRegStr $0 HKCU "${CHAVE}" "InstallLocation"
  ${If} $0 != ""
  ${AndIf} $0 != "$INSTDIR"
    MessageBox MB_ICONSTOP "O Nexo ${VERSAO} está em $0. Escolha essa pasta para reinstalar ou desinstale essa versão antes de mudar o destino." /SD IDOK
    SetErrorLevel 2
    Abort
  ${EndIf}
  ClearErrors
  CreateDirectory "$INSTDIR"
  IfErrors sem_permissao
  GetFullPathName $3 "$INSTDIR"
  IfErrors sem_permissao
  StrCmp $3 "" sem_permissao
  StrCpy $INSTDIR "$3"
  ${If} $0 == ""
    ; Não misture arquivos de outra instalação com uma cópia nova.
    FindFirst $1 $2 "$INSTDIR\*"
    IfErrors sem_permissao
    loop_arquivos:
      StrCmp $2 "" fim_arquivos
      StrCmp $2 "." proximo_arquivo
      StrCmp $2 ".." proximo_arquivo
      FindClose $1
      MessageBox MB_ICONSTOP "Escolha uma pasta vazia ou nova para manter suas versões separadas." /SD IDOK
      SetErrorLevel 3
      Abort
    proximo_arquivo:
      FindNext $1 $2
      Goto loop_arquivos
    fim_arquivos:
    FindClose $1
  ${EndIf}
  ClearErrors
  GetTempFileName $1 "$INSTDIR"
  IfErrors sem_permissao
  Delete "$1"
  IfErrors sem_permissao
  SetErrorLevel 0
  Return
  sem_permissao:
    MessageBox MB_ICONSTOP "O Nexo precisa de uma pasta com permissão de escrita. Escolha outra pasta." /SD IDOK
    SetErrorLevel 4
    Abort
FunctionEnd

Section "Nexo"
  SetShellVarContext current
  SetOutPath "$INSTDIR"
  File "..\Nexo.exe"
  SetOverwrite off
  File "..\builds\nexo_config.ini"
  SetOverwrite on
  CreateDirectory "$INSTDIR\quadros"
  WriteUninstaller "$INSTDIR\Desinstalar.exe"
  CreateShortcut "$SMPROGRAMS\${PROGRAMA}.lnk" "$INSTDIR\Nexo.exe"
  WriteRegStr HKCU "${CHAVE}" "DisplayName" "${PROGRAMA}"
  WriteRegStr HKCU "${CHAVE}" "DisplayVersion" "${VERSAO}"
  WriteRegStr HKCU "${CHAVE}" "Publisher" "André"
  WriteRegStr HKCU "${CHAVE}" "DisplayIcon" "$INSTDIR\Nexo.exe"
  WriteRegStr HKCU "${CHAVE}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${CHAVE}" "UninstallString" '"$INSTDIR\Desinstalar.exe"'
  WriteRegStr HKCU "${CHAVE}" "QuietUninstallString" '"$INSTDIR\Desinstalar.exe" /S'
  WriteRegDWORD HKCU "${CHAVE}" "NoModify" 1
  WriteRegDWORD HKCU "${CHAVE}" "NoRepair" 1
SectionEnd

Function un.onInit
  ; O desinstalador só pode tocar sua própria pasta de instalação.
  ReadRegStr $0 HKCU "${CHAVE}" "InstallLocation"
  StrCmp $INSTDIR "$0" +2 0
  Abort
FunctionEnd

Section "Uninstall"
  SetShellVarContext current
  ; Uma instalação diferente pode ser a responsável por abrir os quadros.
  ReadRegStr $0 HKCU "Software\Classes\Nexo.Quadro\shell\open\command" ""
  ${If} $0 == '"$INSTDIR\Nexo.exe" "%1"'
    ReadRegStr $1 HKCU "Software\Classes\.nexo" ""
    ${If} $1 == "Nexo.Quadro"
      DeleteRegValue HKCU "Software\Classes\.nexo" ""
    ${EndIf}
    DeleteRegValue HKCU "Software\Classes\.nexo\OpenWithProgids" "Nexo.Quadro"
    DeleteRegKey HKCU "Software\Classes\Nexo.Quadro"
    System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
  ${EndIf}
  Delete "$SMPROGRAMS\${PROGRAMA}.lnk"
  Delete "$INSTDIR\Nexo.exe"
  Delete "$INSTDIR\Desinstalar.exe"
  ; Remove o INI distribuído somente se o conteúdo continuar idêntico.
  FileOpen $0 "$INSTDIR\nexo_config.ini" r
  IfErrors +6
  FileRead $0 $1
  FileRead $0 $2
  FileClose $0
  StrCmp "$1$2" "pasta_quadros=quadros" 0 +2
  Delete "$INSTDIR\nexo_config.ini"
  DeleteRegKey HKCU "${CHAVE}"
  RMDir "$INSTDIR\quadros"
  RMDir "$INSTDIR"
  StrCmp $INSTDIR "$LOCALAPPDATA\Programs\Nexo\${VERSAO}" 0 +2
  RMDir "$LOCALAPPDATA\Programs\Nexo"
SectionEnd
