{ Public program-file state only. These records are not publisher signatures. }
type
  TInstallationFileInfo = record
    Attributes: LongWord;
    Created, Accessed, Written: TUpdateFileTime;
    Volume, SizeHigh, SizeLow, Links, IndexHigh, IndexLow: LongWord;
  end;
  TInstallationRecord = record
    Present: Boolean;
    Version, Sequence, Hash: String;
  end;
  TInstallationHandles = array of THandle;
  TInstallationFindData = record
    Attributes: LongWord;
    Created, Accessed, Written: TUpdateFileTime;
    SizeHigh, SizeLow, Reserved0, Reserved1: LongWord;
    Name: array[0..259] of Char;
    Alternate: array[0..13] of Char;
  end;

var
  InstallationMutex: THandle;
  InstallationPins: TInstallationHandles;
  InstallationEntries: Integer;

function InstallationFileInfo(Handle: THandle; var Info: TInstallationFileInfo): Integer;
  external 'GetFileInformationByHandle@kernel32.dll stdcall';
function InstallationMutexCreate(Security: LongWord; Own: Integer; Name: String): THandle;
  external 'CreateMutexW@kernel32.dll stdcall';
function InstallationMove(Source, Destination: String; Flags: LongWord): Integer;
  external 'MoveFileExW@kernel32.dll stdcall';
function InstallationWrite(Handle: THandle; Buffer: AnsiString; Count: LongWord; var Written: LongWord; Overlapped: LongWord): Integer;
  external 'WriteFile@kernel32.dll stdcall';
function InstallationFlush(Handle: THandle): Integer;
  external 'FlushFileBuffers@kernel32.dll stdcall';
function InstallationPid: LongWord;
  external 'GetCurrentProcessId@kernel32.dll stdcall';
function InstallationCurrentProcess: THandle;
  external 'GetCurrentProcess@kernel32.dll stdcall';
function InstallationFindFirst(Path: String; var Data: TInstallationFindData): THandle;
  external 'FindFirstFileW@kernel32.dll stdcall';
function InstallationFindNext(Handle: THandle; var Data: TInstallationFindData): Integer;
  external 'FindNextFileW@kernel32.dll stdcall';
function InstallationFindClose(Handle: THandle): Integer;
  external 'FindClose@kernel32.dll stdcall';
#ifdef RelayRecoveryProbe
  #if RelayAppId != "68e09dab-cada-4de3-b9d3-e2a9bdb8036c"
    #error Recovery probes require the isolated fixture AppId
  #endif
procedure InstallationExit(Code: LongWord);
  external 'ExitProcess@kernel32.dll stdcall';
#endif

function InstallationAcquire: Boolean;
var LastError: LongWord;
begin
  Result := False;
  InstallationMutex := InstallationMutexCreate(0, 0, 'Local\RelayInstall-{#RelayAppId}');
  LastError := DLLGetLastError;
  if InstallationMutex = 0 then exit;
  if LastError = 183 then begin
    CloseFile(InstallationMutex); InstallationMutex := 0;
    Log('Another installer or uninstaller for this Relay installation is running.');
    exit;
  end;
  Result := True;
end;

procedure InstallationReleasePins;
var I: Integer;
begin
  for I := GetArrayLength(InstallationPins) - 1 downto 0 do CloseFile(InstallationPins[I]);
  SetArrayLength(InstallationPins, 0);
end;

procedure InstallationRelease;
begin
  InstallationReleasePins;
  if InstallationMutex <> 0 then begin CloseFile(InstallationMutex); InstallationMutex := 0; end;
end;

function InstallationPinFolder(Path: String; var Error: String): Boolean;
var Handle: THandle; Info: TInstallationFileInfo; Count: Integer;
begin
  Result := False;
  Handle := OpenForWrite(Path, $80, 1, 0, OpenExisting, $02200000, 0);
  if Handle = -1 then begin Error := 'The program folder is busy or cannot be checked. Existing files were left in place.'; exit; end;
  if (InstallationFileInfo(Handle, Info) = 0) or
    ((Info.Attributes and ($10 or ReparsePoint)) <> $10) then begin
    CloseFile(Handle); Error := 'The program folder is not a direct directory. Existing files were left in place.'; exit;
  end;
  Count := GetArrayLength(InstallationPins);
  if Count >= 8192 then begin CloseFile(Handle); Error := 'The program folder exceeds the installation check limit.'; exit; end;
  SetArrayLength(InstallationPins, Count + 1); InstallationPins[Count] := Handle;
  Result := True;
end;

function InstallationPinAncestors(Path: String; var Error: String): Boolean;
var Parent: String;
begin
  Result := False;
  if not DirectLocalPath(Path, Error) then exit;
  Parent := ExtractFileDir(RemoveBackslashUnlessRoot(Path));
  if not SamePath(Parent, Path) and (Parent <> '') then
    if not InstallationPinAncestors(Parent, Error) then exit;
  if DirExists(Path) then begin
    if not InstallationPinFolder(Path, Error) then exit;
  end else begin Error := 'The program folder could not be opened.'; exit; end;
  Result := True;
end;

function InstallationRegularPath(Path: String; AllowMissing: Boolean; var Error: String): Boolean;
var Handle: THandle; Info: TInstallationFileInfo; Attributes, LastError: LongWord;
begin
  Result := False;
  if not DirectLocalPath(Path, Error) then exit;
  Attributes := FileAttributes(Path);
  if Attributes = InvalidAttributes then begin
    LastError := DLLGetLastError;
    if AllowMissing and ((LastError = 2) or (LastError = 3)) then Result := True
    else Error := 'A required program file could not be checked.';
    exit;
  end;
  Handle := OpenForWrite(Path, $80, ShareAll, 0, OpenExisting, $02200000, 0);
  if Handle = -1 then begin Error := 'A program file is busy or cannot be checked.'; exit; end;
  try
    if (InstallationFileInfo(Handle, Info) = 0) or
      ((Info.Attributes and ($10 or ReparsePoint)) <> 0) or (Info.Links <> 1) then begin
      Error := 'Program files must be regular files without links. Existing files were left in place.'; exit;
    end;
    Result := True;
  finally CloseFile(Handle); end;
end;

function InstallationHash(Path: String): String;
var Handle: THandle; Info: TInstallationFileInfo; Error: String;
begin
  if not InstallationPinAncestors(ExtractFileDir(Path), Error) then RaiseException(Error);
  Handle := OpenForWrite(Path, $81, 1, 0, OpenExisting, $02200000, 0);
  if Handle = -1 then RaiseException('A required program file cannot be opened for verification.');
  try
    if (InstallationFileInfo(Handle, Info) = 0) or
      ((Info.Attributes and ($10 or ReparsePoint)) <> 0) or (Info.Links <> 1) then
      RaiseException('A required program file is not a regular file without links.');
    { Sharing denies writes and replacement while the support function hashes
      this same pinned, direct filename. No private profile file is involved. }
    Result := Lowercase(GetSHA256OfFile(Path));
  finally CloseFile(Handle); end;
end;

function InstallationFoundName(Data: TInstallationFindData): String;
var I: Integer;
begin
  Result := '';
  for I := 0 to 259 do begin
    if Data.Name[I] = #0 then exit;
    Result := Result + Data.Name[I];
  end;
  RaiseException('A program filename exceeds the check limit.');
end;

function InstallationFolderEmpty(Path: String; var Empty: Boolean; var Error: String): Boolean;
var Data: TInstallationFindData; Handle: THandle; Name: String; LastError: LongWord;
begin
  Result := False; Empty := True;
  Handle := InstallationFindFirst(AddBackslash(Path) + '*', Data);
  if Handle = -1 then begin
    LastError := DLLGetLastError;
    if LastError = 2 then Result := True else Error := 'The existing program folder cannot be listed.';
    exit;
  end;
  try
    repeat
      Name := InstallationFoundName(Data);
      if (Name <> '.') and (Name <> '..') then Empty := False;
    until InstallationFindNext(Handle, Data) = 0;
    LastError := DLLGetLastError;
    if LastError <> 18 then begin Error := 'The existing program folder cannot be listed completely.'; exit; end;
    Result := True;
  finally InstallationFindClose(Handle); end;
end;

function InstallationCheckTree(Path: String; Depth: Integer; var Error: String): Boolean;
var Search: TInstallationFindData; Handle: THandle; Name, Child: String; Attributes, LastError: LongWord;
begin
  Result := False;
  if Depth > 16 then begin Error := 'The program folder exceeds the installation check limit.'; exit; end;
  if not DirExists(Path) then begin Result := True; exit; end;
  if not InstallationPinFolder(Path, Error) then exit;
  Handle := InstallationFindFirst(AddBackslash(Path) + '*', Search);
  if Handle <> -1 then begin
    try
      repeat
        Name := InstallationFoundName(Search);
        if (Name <> '.') and (Name <> '..') then begin
          InstallationEntries := InstallationEntries + 1;
          if InstallationEntries > 8192 then begin Error := 'The program folder exceeds the installation check limit.'; exit; end;
          Child := AddBackslash(Path) + Name;
          if not DirectLocalPath(Child, Error) then exit;
          Attributes := FileAttributes(Child);
          if Attributes = InvalidAttributes then begin Error := 'A program path changed during checking.'; exit; end;
          if (Attributes and $10) <> 0 then begin
            if not InstallationCheckTree(Child, Depth + 1, Error) then exit;
          end else if not InstallationRegularPath(Child, False, Error) then exit;
        end;
      until InstallationFindNext(Handle, Search) = 0;
      LastError := DLLGetLastError;
      if LastError <> 18 then begin Error := 'The program folder cannot be listed completely.'; exit; end;
    finally InstallationFindClose(Handle); end;
  end else begin
    LastError := DLLGetLastError;
    if (LastError <> 2) and (LastError <> 18) then begin Error := 'The program folder cannot be listed.'; exit; end;
  end;
  Result := True;
end;

function InstallationHex(Value: String; Count: Integer): Boolean;
var I: Integer;
begin
  Result := False;
  if Length(Value) <> Count then exit;
  for I := 1 to Count do
    if not (((Value[I] >= '0') and (Value[I] <= '9')) or ((Value[I] >= 'a') and (Value[I] <= 'f'))) then exit;
  Result := True;
end;

function InstallationSequence(Value: String): Boolean;
var I: Integer;
begin
  Result := False;
  if Length(Value) <> 14 then exit;
  for I := 1 to 14 do if (Value[I] < '0') or (Value[I] > '9') then exit;
  Result := True;
end;

{ Same bounded release grammar as the runtime and builder. Version syntax is
  not publisher authority and does not replace the sequence/hash rollback floor.
  SemVer u64 core, optional prerelease, <=64 ASCII characters, no build metadata. }
function InstallationVersionNumber(Value: String): Boolean;
var I: Integer;
begin
  Result := False;
  if (Length(Value) = 0) or (Length(Value) > 20) then exit;
  if (Length(Value) > 1) and (Value[1] = '0') then exit;
  for I := 1 to Length(Value) do if (Value[I] < '0') or (Value[I] > '9') then exit;
  if (Length(Value) = 20) and (Value > '18446744073709551615') then exit;
  Result := True;
end;

function InstallationVersionIdentifier(Value: String): Boolean;
var I: Integer; Numeric: Boolean;
begin
  Result := False;
  if Length(Value) = 0 then exit;
  Numeric := True;
  for I := 1 to Length(Value) do begin
    if (Value[I] < '0') or (Value[I] > '9') then begin
      Numeric := False;
      if not (((Value[I] >= 'A') and (Value[I] <= 'Z')) or
        ((Value[I] >= 'a') and (Value[I] <= 'z')) or (Value[I] = '-')) then exit;
    end;
  end;
  if Numeric and (Length(Value) > 1) and (Value[1] = '0') then exit;
  Result := True;
end;

function InstallationVersion(Value: String): Boolean;
var Core, Pre, Part: String; Dash, Start, I, Count: Integer; Separator: Boolean;
begin
  Result := False;
  if (Length(Value) = 0) or (Length(Value) > 64) then exit;
  Dash := Pos('-', Value); Core := Value; Pre := '';
  if Dash > 0 then begin
    Core := Copy(Value, 1, Dash - 1); Pre := Copy(Value, Dash + 1, Length(Value));
    if Length(Pre) = 0 then exit;
  end;
  Start := 1; Count := 0;
  for I := 1 to Length(Core) + 1 do begin
    if I > Length(Core) then Separator := True else Separator := Core[I] = '.';
    if Separator then begin
      Part := Copy(Core, Start, I - Start);
      if not InstallationVersionNumber(Part) then exit;
      Count := Count + 1; Start := I + 1;
    end;
  end;
  if Count <> 3 then exit;
  if Dash > 0 then begin
    Start := 1;
    for I := 1 to Length(Pre) + 1 do begin
      if I > Length(Pre) then Separator := True else Separator := Pre[I] = '.';
      if Separator then begin
        Part := Copy(Pre, Start, I - Start);
        if not InstallationVersionIdentifier(Part) then exit;
        Start := I + 1;
      end;
    end;
  end;
  Result := True;
end;

function InstallationReadRecord(Path: String; Legacy: Boolean; var Item: TInstallationRecord; var Error: String): Boolean;
var Handle: THandle; Info: TInstallationFileInfo; Raw: AnsiString; Lines: TArrayOfString;
  I, Split, Seen, Bit: Integer; Key, Value: String; Attributes, LastError: LongWord;
begin
  Result := False; Item.Present := False; Item.Version := ''; Item.Sequence := ''; Item.Hash := '';
  if not DirectLocalPath(Path, Error) then exit;
  Attributes := FileAttributes(Path);
  if Attributes = InvalidAttributes then begin
    LastError := DLLGetLastError;
    if (LastError = 2) or (LastError = 3) then begin Result := True; exit; end;
    Error := 'The installation record cannot be checked.'; exit;
  end;
  Item.Present := True;
  Handle := OpenForWrite(Path, $81, 1, 0, OpenExisting, $02200000, 0);
  if Handle = -1 then begin Error := 'The installation record is busy or cannot be checked.'; exit; end;
  try
    Error := 'The installation record is incomplete or invalid. Existing files were left in place.';
    if (InstallationFileInfo(Handle, Info) = 0) or
      ((Info.Attributes and ($10 or ReparsePoint)) <> 0) or (Info.Links <> 1) or
      (Info.SizeHigh <> 0) or (Info.SizeLow = 0) or (Info.SizeLow > 4096) then exit;
    if not LoadStringFromFile(Path, Raw) then exit;
    if (Length(Raw) <> Info.SizeLow) or (Raw[Length(Raw)] <> #10) then exit;
    for I := 1 to Length(Raw) do
      if not ((Raw[I] = #10) or (Raw[I] = #13) or ((Ord(Raw[I]) >= 32) and (Ord(Raw[I]) <= 126))) then exit;
    if not LoadStringsFromFile(Path, Lines) then exit;
    if (GetArrayLength(Lines) < 5) or (GetArrayLength(Lines) > 6) or (Lines[0] <> '[Relay]') then exit;
    Seen := 0;
    for I := 1 to GetArrayLength(Lines) - 1 do begin
      Split := Pos('=', Lines[I]); if Split = 0 then exit;
      Key := Copy(Lines[I], 1, Split - 1); Value := Copy(Lines[I], Split + 1, Length(Lines[I]));
      Bit := 0;
      if Key = 'Schema' then begin Bit := 1; if Value <> '1' then exit; end
      else if Key = 'AppId' then begin Bit := 2; if Value <> '{#RelayAppId}' then exit; end
      else if Key = 'Version' then begin Bit := 4; if not InstallationVersion(Value) then exit; Item.Version := Value; end
      else if Key = 'Sequence' then begin Bit := 8; if not InstallationSequence(Value) then exit; Item.Sequence := Value; end
      else if Key = 'PayloadSHA256' then begin Bit := 16; if not InstallationHex(Value, 64) then exit; Item.Hash := Value; end
      else exit;
      if (Seen and Bit) <> 0 then exit;
      Seen := Seen or Bit;
    end;
    if (Seen <> 31) and not (Legacy and (Seen = 30)) then exit;
    Result := True; Error := '';
  finally CloseFile(Handle); end;
end;

function InstallationRecords(Path: String; RequireComplete: Boolean; var HasRecord: Boolean; var Error: String): Boolean;
var Items: array[0..3] of TInstallationRecord; I, J: Integer; Name: String;
begin
  Result := False; HasRecord := False;
  for I := 0 to 3 do begin
    case I of
      0: Name := 'relay-installation.ini';
      1: Name := 'relay-install-pending.ini';
      2: Name := 'relay-install-pending.tmp';
      3: Name := 'relay-installation.tmp';
    end;
    if not InstallationReadRecord(AddBackslash(Path) + Name, I = 0, Items[I], Error) then exit;
    if Items[I].Present then begin
      HasRecord := True;
      if (Items[I].Sequence > '{#ReleaseSequence}') or
        ((Items[I].Sequence = '{#ReleaseSequence}') and (Items[I].Hash <> '{#ReleasePayloadHash}')) then begin
        Error := 'A newer or conflicting Relay build is recorded. This installer will leave it in place.'; exit;
      end;
      for J := 0 to I - 1 do
        if Items[J].Present and (Items[J].Sequence = Items[I].Sequence) and (Items[J].Hash <> Items[I].Hash) then begin
          Error := 'The installation records conflict. Existing files were left in place.'; exit;
        end;
    end;
  end;
  if RequireComplete then begin
    if not Items[0].Present or (Items[0].Sequence <> '{#ReleaseSequence}') or
      (Items[0].Hash <> '{#ReleasePayloadHash}') or Items[1].Present or Items[2].Present or Items[3].Present then begin
      Error := 'Installation needs repair. Run the Relay installer again before removing it.'; exit;
    end;
  end;
  Result := True;
end;

function InstallationNewFile(Path: String; Bytes: AnsiString; var Error: String): Boolean;
var Handle: THandle; Info: TInstallationFileInfo; Written: LongWord;
begin
  Result := False;
  if not DirectLocalPath(Path, Error) then exit;
  Handle := OpenForWrite(Path, GenericWrite, 0, 0, 1, $80200000, 0);
  if Handle = -1 then begin Error := 'The new installation record cannot be created safely.'; exit; end;
  try
    if (InstallationFileInfo(Handle, Info) = 0) or ((Info.Attributes and ($10 or ReparsePoint)) <> 0) or (Info.Links <> 1) then begin
      Error := 'The new installation record is not a regular file.'; exit;
    end;
    if (InstallationWrite(Handle, Bytes, Length(Bytes), Written, 0) = 0) or
      (Written <> Length(Bytes)) or (InstallationFlush(Handle) = 0) then begin
      Error := 'The installation record could not be saved completely. Run the installer again.'; exit;
    end;
    Result := True;
  finally CloseFile(Handle); end;
end;

procedure InstallationProbe(Checkpoint: String);
#ifdef RelayRecoveryProbe
var Error: String;
#endif
begin
#ifdef RelayRecoveryProbe
  if Checkpoint = '{#RelayRecoveryProbe}' then begin
    if not InstallationNewFile(ExpandConstant('{app}\relay-recovery-probe.txt'), Utf8Encode(Checkpoint + #13#10), Error) then RaiseException(Error);
    InstallationExit(77);
  end;
#endif
end;

function InstallationPromote(Path, TempName, LiveName: String; LiveLegacy: Boolean; var Error: String): Boolean;
var Temp, Live: TInstallationRecord; TempPath, LivePath: String;
begin
  Result := False;
  TempPath := AddBackslash(Path) + TempName; LivePath := AddBackslash(Path) + LiveName;
  if not InstallationReadRecord(TempPath, False, Temp, Error) then exit;
  if not InstallationReadRecord(LivePath, LiveLegacy, Live, Error) then exit;
  if Temp.Present then begin
    if not Live.Present or (Temp.Sequence > Live.Sequence) then begin
      if InstallationMove(TempPath, LivePath, 9) = 0 then begin Error := 'The installation record could not be published safely.'; exit; end;
    end else begin
      if (Temp.Sequence = Live.Sequence) and (Temp.Hash <> Live.Hash) then begin Error := 'The installation records conflict.'; exit; end;
      if not DeleteFile(TempPath) then begin Error := 'The previous temporary installation record cannot be removed.'; exit; end;
    end;
  end;
  Result := True;
end;

function InstallationPublish(Path, TempName, LiveName: String; var Error: String): Boolean;
var Bytes: AnsiString; TempPath, LivePath: String; Item: TInstallationRecord;
begin
  Result := False;
  TempPath := AddBackslash(Path) + TempName; LivePath := AddBackslash(Path) + LiveName;
  if not InstallationReadRecord(LivePath, LiveName = 'relay-installation.ini', Item, Error) then exit;
  if Item.Present and (Item.Version = '{#RelayVersion}') and (Item.Sequence = '{#ReleaseSequence}') and (Item.Hash = '{#ReleasePayloadHash}') then begin Result := True; exit; end;
  Bytes := Utf8Encode('[Relay]' + #13#10 + 'Schema=1' + #13#10 + 'AppId={#RelayAppId}' + #13#10 + 'Version={#RelayVersion}' + #13#10 + 'Sequence={#ReleaseSequence}' + #13#10 + 'PayloadSHA256={#ReleasePayloadHash}' + #13#10);
  if not InstallationNewFile(TempPath, Bytes, Error) then exit;
  if TempName = 'relay-install-pending.tmp' then InstallationProbe('temp');
  if InstallationMove(TempPath, LivePath, 9) = 0 then begin Error := 'The new installation record could not be published. Run the installer again.'; exit; end;
  Result := True;
end;

procedure InstallationBegin;
var Error, Path: String; HasRecord: Boolean;
begin
  Path := ExpandConstant('{app}');
  if not SuitableInstallFolder(Path, Error) then RaiseException(Error);
  if not WaitForProgramsClosed(Path, ProgramWaitSeconds, Error) then RaiseException(Error);
  if not ForceDirectories(Path) then RaiseException('The Relay program folder could not be created.');
  if not InstallationPinAncestors(Path, Error) then RaiseException(Error);
  InstallationEntries := 0;
  if not InstallationCheckTree(Path, 0, Error) then RaiseException(Error);
  if not InstallationRecords(Path, False, HasRecord, Error) then RaiseException(Error);
  if not InstallationPromote(Path, 'relay-install-pending.tmp', 'relay-install-pending.ini', False, Error) then RaiseException(Error);
  if not InstallationPromote(Path, 'relay-installation.tmp', 'relay-installation.ini', True, Error) then RaiseException(Error);
  if not InstallationPublish(Path, 'relay-install-pending.tmp', 'relay-install-pending.ini', Error) then RaiseException(Error);
  { Advance the old compatible marker before changing payload, preventing a
    sequential pre-journal installer from reinstalling an older payload. }
  if not InstallationPublish(Path, 'relay-installation.tmp', 'relay-installation.ini', Error) then RaiseException(Error);
  InstallationProbe('intent');
end;

procedure InstallationCheckFile(Name: String);
var Error: String;
begin
  if not InstallationRegularPath(ExpandConstant('{app}\') + Name, True, Error) then RaiseException(Error);
end;

procedure InstallationPayloadInstalled;
begin InstallationProbe('payload'); end;

procedure InstallationMarkerInstalled;
begin InstallationProbe('committed'); end;

function InstallationFinalFiles(var Error: String): Boolean;
var Path, Uninstaller: String;
begin
  Result := False;
  Path := ExpandConstant('{app}');
#include Stage + "\generated-final-validation.iss"
  { Repair may choose unins001 after an interrupted, unfinalized unins000.
    Verify the current native uninstaller, never an assumed old filename. }
  Uninstaller := ExpandConstant('{uninstallexe}');
  if not SamePath(ExtractFileDir(Uninstaller), Path) then begin Error := 'The current uninstaller is outside the program folder.'; exit; end;
  if not InstallationRegularPath(Uninstaller, False, Error) then exit;
  if not InstallationRegularPath(ChangeFileExt(Uninstaller, '.dat'), False, Error) then exit;
  Result := True;
end;

procedure InstallationFinish;
var Error: String; Item: TInstallationRecord; HasRecord: Boolean; Path: String;
begin
  Path := ExpandConstant('{app}');
  if not InstallationFinalFiles(Error) then RaiseException(Error);
  if not InstallationRecords(Path, False, HasRecord, Error) then RaiseException(Error);
  if not InstallationReadRecord(AddBackslash(Path) + 'relay-installation.ini', False, Item, Error) or
    not Item.Present or (Item.Sequence <> '{#ReleaseSequence}') or (Item.Hash <> '{#ReleasePayloadHash}') then RaiseException('The completed installation record could not be checked.');
  if not InstallationReadRecord(AddBackslash(Path) + 'relay-install-pending.ini', False, Item, Error) or
    not Item.Present or (Item.Sequence <> '{#ReleaseSequence}') or (Item.Hash <> '{#ReleasePayloadHash}') then RaiseException('The installation completion record could not be checked.');
  if FileAttributes(AddBackslash(Path) + 'relay-install-pending.tmp') <> InvalidAttributes then RaiseException('A temporary installation record still needs repair.');
  if FileAttributes(AddBackslash(Path) + 'relay-installation.tmp') <> InvalidAttributes then RaiseException('A temporary installation record still needs repair.');
  InstallationProbe('done');
  if not DeleteFile(AddBackslash(Path) + 'relay-install-pending.ini') then RaiseException('Installation needs repair. Run the Relay installer again.');
end;

function InstallerIdentity(Param: String): String;
var Created, Exited, KernelTime, UserTime: TUpdateFileTime;
begin
  if UpdateProcessTimes(InstallationCurrentProcess, Created, Exited, KernelTime, UserTime) = 0 then RaiseException('The installer identity could not be checked.');
  Result := IntToStr(InstallationPid) + '-' + IntToStr(Created.Low) + '-' + IntToStr(Created.High);
end;
