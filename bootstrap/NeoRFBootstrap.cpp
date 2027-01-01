#include <windows.h>
#include <compressapi.h>

#include <algorithm>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <string>
#include <vector>

#include "resource.h"

namespace {

constexpr uint64_t kFnvOffset = 14695981039346656037ull;
constexpr uint64_t kFnvPrime = 1099511628211ull;
constexpr size_t kMaxEntrySize = 512ull * 1024ull * 1024ull;
constexpr char kMagic[8] = {'N', 'R', 'F', 'P', 'K', 'G', '0', '1'};

std::wstring NeoRFErrorMessage(DWORD code) {
  wchar_t* buffer = nullptr;
  const DWORD length = FormatMessageW(
      FORMAT_MESSAGE_ALLOCATE_BUFFER | FORMAT_MESSAGE_FROM_SYSTEM |
          FORMAT_MESSAGE_IGNORE_INSERTS,
      nullptr, code, MAKELANGID(LANG_NEUTRAL, SUBLANG_DEFAULT),
      reinterpret_cast<LPWSTR>(&buffer), 0, nullptr);
  if (length == 0 || buffer == nullptr) {
    wchar_t fallback[64];
    swprintf_s(fallback, L"错误代码 %lu", static_cast<unsigned long>(code));
    return fallback;
  }
  std::wstring text(buffer, length);
  LocalFree(buffer);
  while (!text.empty() &&
         (text.back() == L'\r' || text.back() == L'\n' || text.back() == L' ')) {
    text.pop_back();
  }
  return text;
}

[[noreturn]] void NeoRFFail(const std::wstring& message) {
  MessageBoxW(nullptr, message.c_str(), L"NeoRF", MB_OK | MB_ICONERROR);
  ExitProcess(1);
}

std::wstring NeoRFJoinPath(const std::wstring& base, const std::wstring& name) {
  if (base.empty()) {
    return name;
  }
  const wchar_t last = base.back();
  if (last == L'\\' || last == L'/') {
    return base + name;
  }
  return base + L"\\" + name;
}

std::wstring NeoRFParentDirectory(const std::wstring& path) {
  const size_t pos = path.find_last_of(L"\\/");
  if (pos == std::wstring::npos) {
    return L"";
  }
  if (pos == 0) {
    return path.substr(0, 1);
  }
  if (pos == 2 && path[1] == L':') {
    return path.substr(0, 3);
  }
  return path.substr(0, pos);
}

std::wstring NeoRFModulePath() {
  std::wstring buffer(512, L'\0');
  for (;;) {
    const DWORD length = GetModuleFileNameW(
        nullptr, buffer.data(), static_cast<DWORD>(buffer.size()));
    if (length == 0) {
      return L"";
    }
    if (length < buffer.size()) {
      buffer.resize(length);
      return buffer;
    }
    buffer.resize(buffer.size() * 2);
  }
}

bool NeoRFDirectoryExists(const std::wstring& path) {
  const DWORD attributes = GetFileAttributesW(path.c_str());
  return attributes != INVALID_FILE_ATTRIBUTES &&
         (attributes & FILE_ATTRIBUTE_DIRECTORY) != 0;
}

bool NeoRFFileExists(const std::wstring& path) {
  const DWORD attributes = GetFileAttributesW(path.c_str());
  return attributes != INVALID_FILE_ATTRIBUTES &&
         (attributes & FILE_ATTRIBUTE_DIRECTORY) == 0;
}

bool NeoRFEnsureDirectory(const std::wstring& path) {
  if (path.empty()) {
    return false;
  }
  if (NeoRFDirectoryExists(path)) {
    return true;
  }
  size_t start = 0;
  if (path.size() >= 3 && path[1] == L':' &&
      (path[2] == L'\\' || path[2] == L'/')) {
    start = 3;
  }
  for (size_t index = start; index <= path.size(); ++index) {
    if (index != path.size() && path[index] != L'\\' && path[index] != L'/') {
      continue;
    }
    if (index == 0) {
      continue;
    }
    const std::wstring current = path.substr(0, index);
    if (NeoRFDirectoryExists(current)) {
      continue;
    }
    if (!CreateDirectoryW(current.c_str(), nullptr) &&
        GetLastError() != ERROR_ALREADY_EXISTS) {
      return false;
    }
  }
  return NeoRFDirectoryExists(path);
}

void NeoRFDeleteTree(const std::wstring& path) {
  const DWORD attributes = GetFileAttributesW(path.c_str());
  if (attributes == INVALID_FILE_ATTRIBUTES) {
    return;
  }
  if ((attributes & FILE_ATTRIBUTE_REPARSE_POINT) != 0) {
    if ((attributes & FILE_ATTRIBUTE_DIRECTORY) != 0) {
      RemoveDirectoryW(path.c_str());
    } else {
      DeleteFileW(path.c_str());
    }
    return;
  }
  if ((attributes & FILE_ATTRIBUTE_DIRECTORY) == 0) {
    SetFileAttributesW(path.c_str(), FILE_ATTRIBUTE_NORMAL);
    DeleteFileW(path.c_str());
    return;
  }
  WIN32_FIND_DATAW data{};
  const std::wstring pattern = NeoRFJoinPath(path, L"*");
  HANDLE find = FindFirstFileW(pattern.c_str(), &data);
  if (find != INVALID_HANDLE_VALUE) {
    do {
      if (wcscmp(data.cFileName, L".") == 0 ||
          wcscmp(data.cFileName, L"..") == 0) {
        continue;
      }
      NeoRFDeleteTree(NeoRFJoinPath(path, data.cFileName));
    } while (FindNextFileW(find, &data));
    FindClose(find);
  }
  SetFileAttributesW(path.c_str(), FILE_ATTRIBUTE_NORMAL);
  RemoveDirectoryW(path.c_str());
}

bool NeoRFUtf8ToWide(const std::string& text, std::wstring& wide) {
  if (text.empty()) {
    return false;
  }
  const int length = MultiByteToWideChar(
      CP_UTF8, MB_ERR_INVALID_CHARS, text.data(), static_cast<int>(text.size()),
      nullptr, 0);
  if (length <= 0) {
    return false;
  }
  wide.resize(static_cast<size_t>(length));
  return MultiByteToWideChar(CP_UTF8, MB_ERR_INVALID_CHARS, text.data(),
                             static_cast<int>(text.size()), wide.data(),
                             length) == length;
}

bool NeoRFValidEntryPath(const std::wstring& path) {
  if (path.empty() || path.size() > 1024) {
    return false;
  }
  if (path.front() == L'\\' || path.front() == L'/') {
    return false;
  }
  size_t segmentLength = 0;
  for (const wchar_t value : path) {
    if (value < 0x20 || value == L'<' || value == L'>' || value == L':' ||
        value == L'"' || value == L'|' || value == L'?' || value == L'*') {
      return false;
    }
    if (value == L'\\' || value == L'/') {
      if (segmentLength == 0) {
        return false;
      }
      segmentLength = 0;
      continue;
    }
    ++segmentLength;
  }
  if (segmentLength == 0) {
    return false;
  }
  size_t start = 0;
  while (start <= path.size()) {
    size_t end = path.find_first_of(L"\\/", start);
    if (end == std::wstring::npos) {
      end = path.size();
    }
    const std::wstring segment = path.substr(start, end - start);
    if (segment == L"." || segment == L"..") {
      return false;
    }
    start = end + 1;
  }
  return true;
}

std::wstring NeoRFToWindowsRelative(const std::wstring& path) {
  std::wstring result = path;
  std::replace(result.begin(), result.end(), L'/', L'\\');
  return result;
}

uint16_t NeoRFReadU16(const BYTE* data) {
  return static_cast<uint16_t>(data[0]) |
         static_cast<uint16_t>(static_cast<uint16_t>(data[1]) << 8);
}

uint32_t NeoRFReadU32(const BYTE* data) {
  return static_cast<uint32_t>(data[0]) |
         (static_cast<uint32_t>(data[1]) << 8) |
         (static_cast<uint32_t>(data[2]) << 16) |
         (static_cast<uint32_t>(data[3]) << 24);
}

uint64_t NeoRFReadU64(const BYTE* data) {
  return static_cast<uint64_t>(NeoRFReadU32(data)) |
         (static_cast<uint64_t>(NeoRFReadU32(data + 4)) << 32);
}

uint32_t NeoRFCrc32(const BYTE* data, size_t size) {
  static uint32_t table[256] = {};
  static bool initialized = false;
  if (!initialized) {
    for (uint32_t index = 0; index < 256; ++index) {
      uint32_t value = index;
      for (int bit = 0; bit < 8; ++bit) {
        value = (value & 1) != 0 ? (value >> 1) ^ 0xEDB88320u : value >> 1;
      }
      table[index] = value;
    }
    initialized = true;
  }
  uint32_t crc = 0xFFFFFFFFu;
  for (size_t index = 0; index < size; ++index) {
    crc = (crc >> 8) ^ table[(crc ^ data[index]) & 0xFF];
  }
  return crc ^ 0xFFFFFFFFu;
}

bool NeoRFDecompressEntry(const BYTE* compressed, size_t compressedSize,
                          BYTE* output, size_t outputSize, DWORD& errorCode) {
  DECOMPRESSOR_HANDLE handle = nullptr;
  if (!CreateDecompressor(COMPRESS_ALGORITHM_XPRESS_HUFF, nullptr, &handle)) {
    errorCode = GetLastError();
    return false;
  }
  SIZE_T written = 0;
  const BOOL ok = Decompress(handle, const_cast<BYTE*>(compressed),
                             compressedSize, output, outputSize, &written);
  const DWORD decompressError = ok ? ERROR_SUCCESS : GetLastError();
  CloseDecompressor(handle);
  if (!ok) {
    errorCode = decompressError;
    return false;
  }
  if (written != outputSize) {
    errorCode = ERROR_BAD_FORMAT;
    return false;
  }
  errorCode = ERROR_SUCCESS;
  return true;
}

bool NeoRFWriteFile(const std::wstring& path, const BYTE* data, size_t size,
                    DWORD& errorCode) {
  HANDLE file = CreateFileW(path.c_str(), GENERIC_WRITE, 0, nullptr,
                            CREATE_ALWAYS, FILE_ATTRIBUTE_NORMAL, nullptr);
  if (file == INVALID_HANDLE_VALUE) {
    errorCode = GetLastError();
    return false;
  }
  size_t offset = 0;
  while (offset < size) {
    const DWORD chunk = static_cast<DWORD>(
        std::min<size_t>(size - offset, static_cast<size_t>(1u << 30)));
    DWORD written = 0;
    if (!WriteFile(file, data + offset, chunk, &written, nullptr) ||
        written == 0) {
      errorCode = GetLastError();
      CloseHandle(file);
      return false;
    }
    offset += written;
  }
  CloseHandle(file);
  return true;
}

bool NeoRFExtractPayload(const BYTE* payload, size_t payloadSize,
                         const std::wstring& targetDirectory,
                         std::wstring& error) {
  if (payloadSize < 12 || memcmp(payload, kMagic, sizeof(kMagic)) != 0) {
    error = L"内嵌数据格式无效。";
    return false;
  }
  const uint32_t count = NeoRFReadU32(payload + 8);
  if (count == 0 || count > 10000) {
    error = L"内嵌数据条目数量无效。";
    return false;
  }
  size_t position = 12;
  for (uint32_t index = 0; index < count; ++index) {
    if (payloadSize - position < 2) {
      error = L"内嵌数据不完整。";
      return false;
    }
    const uint16_t pathLength = NeoRFReadU16(payload + position);
    position += 2;
    if (pathLength == 0 || payloadSize - position < pathLength + 20) {
      error = L"内嵌数据不完整。";
      return false;
    }
    const std::string relativeUtf8(
        reinterpret_cast<const char*>(payload + position),
        static_cast<size_t>(pathLength));
    position += pathLength;
    const uint64_t rawSize = NeoRFReadU64(payload + position);
    position += 8;
    const uint64_t compressedSize = NeoRFReadU64(payload + position);
    position += 8;
    const uint32_t checksum = NeoRFReadU32(payload + position);
    position += 4;
    if (rawSize > kMaxEntrySize || compressedSize > payloadSize - position ||
        compressedSize > kMaxEntrySize) {
      error = L"内嵌数据大小无效。";
      return false;
    }
    std::wstring relative;
    if (!NeoRFUtf8ToWide(relativeUtf8, relative) ||
        !NeoRFValidEntryPath(relative)) {
      error = L"内嵌数据包含非法路径。";
      return false;
    }
    const std::wstring destination =
        NeoRFJoinPath(targetDirectory, NeoRFToWindowsRelative(relative));
    if (!NeoRFEnsureDirectory(NeoRFParentDirectory(destination))) {
      error = L"无法创建目录：" + destination + L"（" +
              NeoRFErrorMessage(GetLastError()) + L"）";
      return false;
    }
    std::vector<BYTE> content(static_cast<size_t>(rawSize));
    if (rawSize != 0) {
      DWORD errorCode = ERROR_SUCCESS;
      if (!NeoRFDecompressEntry(payload + position,
                                static_cast<size_t>(compressedSize),
                                content.data(), content.size(), errorCode)) {
        error = L"解压失败：" + relative + L"（" +
                NeoRFErrorMessage(errorCode) + L"）";
        return false;
      }
      if (NeoRFCrc32(content.data(), content.size()) != checksum) {
        error = L"数据校验失败：" + relative;
        return false;
      }
    }
    DWORD errorCode = ERROR_SUCCESS;
    if (!NeoRFWriteFile(destination, content.data(), content.size(),
                        errorCode)) {
      error = L"无法写入文件：" + destination + L"（" +
              NeoRFErrorMessage(errorCode) + L"）";
      return false;
    }
    position += static_cast<size_t>(compressedSize);
  }
  if (position != payloadSize) {
    error = L"内嵌数据长度不一致。";
    return false;
  }
  return true;
}

std::wstring NeoRFPayloadId(const BYTE* data, size_t size) {
  uint64_t hash = kFnvOffset;
  for (size_t index = 0; index < size; ++index) {
    hash ^= data[index];
    hash *= kFnvPrime;
  }
  wchar_t buffer[17] = {};
  swprintf_s(buffer, L"%016llx", static_cast<unsigned long long>(hash));
  return buffer;
}

bool NeoRFRuntimeName(const std::wstring& name) {
  if (name.size() != 16) {
    return false;
  }
  for (const wchar_t value : name) {
    const bool digit = value >= L'0' && value <= L'9';
    const bool lower = value >= L'a' && value <= L'f';
    if (!digit && !lower) {
      return false;
    }
  }
  return true;
}

std::wstring NeoRFGetCacheRoot(const std::wstring& launcherDirectory) {
  return NeoRFJoinPath(NeoRFJoinPath(launcherDirectory, L"NeoRF"), L"Runtime");
}

void NeoRFCleanupRuntime(const std::wstring& cacheRoot,
                         const std::wstring& currentId) {
  WIN32_FIND_DATAW data{};
  const std::wstring pattern = NeoRFJoinPath(cacheRoot, L"*");
  HANDLE find = FindFirstFileW(pattern.c_str(), &data);
  if (find == INVALID_HANDLE_VALUE) {
    return;
  }
  do {
    if ((data.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY) == 0) {
      continue;
    }
    const std::wstring name = data.cFileName;
    if (name == L"." || name == L".." || name == currentId) {
      continue;
    }
    if (name.rfind(currentId + L".tmp-", 0) == 0) {
      continue;
    }
    if (!NeoRFRuntimeName(name)) {
      continue;
    }
    NeoRFDeleteTree(NeoRFJoinPath(cacheRoot, name));
  } while (FindNextFileW(find, &data));
  FindClose(find);
}

std::wstring NeoRFCommandLineSuffix() {
  const wchar_t* cursor = GetCommandLineW();
  if (cursor == nullptr) {
    return L"";
  }
  while (*cursor == L' ' || *cursor == L'\t') {
    ++cursor;
  }
  if (*cursor == L'"') {
    ++cursor;
    while (*cursor != L'\0' && *cursor != L'"') {
      ++cursor;
    }
    if (*cursor == L'"') {
      ++cursor;
    }
  } else {
    while (*cursor != L'\0' && *cursor != L' ' && *cursor != L'\t') {
      ++cursor;
    }
  }
  return *cursor == L'\0' ? L"" : std::wstring(cursor);
}

}

int APIENTRY wWinMain(HINSTANCE, HINSTANCE, PWSTR, int) {
  const std::wstring executable = NeoRFModulePath();
  if (executable.empty()) {
    NeoRFFail(L"NeoRF 启动失败：无法获取程序路径。");
  }
  const std::wstring launcherDirectory = NeoRFParentDirectory(executable);

  const HRSRC resource = FindResourceW(
      nullptr, MAKEINTRESOURCEW(IDR_NEORF_PAYLOAD), RT_RCDATA);
  if (resource == nullptr) {
    NeoRFFail(L"NeoRF 启动失败：安装包数据损坏，缺少内嵌运行文件。");
  }
  const DWORD payloadSize = SizeofResource(nullptr, resource);
  const HGLOBAL loaded = LoadResource(nullptr, resource);
  const BYTE* payload =
      loaded == nullptr ? nullptr
                        : static_cast<const BYTE*>(LockResource(loaded));
  if (payload == nullptr || payloadSize < 12) {
    NeoRFFail(L"NeoRF 启动失败：安装包数据损坏，无法读取内嵌运行文件。");
  }

  const std::wstring runtimeId =
      NeoRFPayloadId(payload, static_cast<size_t>(payloadSize));
  const std::wstring cacheRoot = NeoRFGetCacheRoot(launcherDirectory);
  const std::wstring runtimeDirectory = NeoRFJoinPath(cacheRoot, runtimeId);
  const std::wstring markerPath =
      NeoRFJoinPath(runtimeDirectory, L".neorf-ready");
  const std::wstring applicationPath =
      NeoRFJoinPath(runtimeDirectory, L"NeoRF.exe");
  const bool ready =
      NeoRFFileExists(markerPath) && NeoRFFileExists(applicationPath);

  if (!ready) {
    if (!NeoRFEnsureDirectory(cacheRoot)) {
      NeoRFFail(L"NeoRF 启动失败：无法创建运行缓存目录。\n" + cacheRoot +
                L"\n" + NeoRFErrorMessage(GetLastError()));
    }
    wchar_t suffix[64] = {};
    swprintf_s(suffix, L".tmp-%lu",
               static_cast<unsigned long>(GetCurrentProcessId()));
    const std::wstring temporaryDirectory = runtimeDirectory + suffix;
    NeoRFDeleteTree(temporaryDirectory);
    if (!NeoRFEnsureDirectory(temporaryDirectory)) {
      NeoRFFail(L"NeoRF 启动失败：无法创建运行缓存目录。\n" +
                temporaryDirectory + L"\n" +
                NeoRFErrorMessage(GetLastError()));
    }
    std::wstring extractionError;
    if (!NeoRFExtractPayload(payload, static_cast<size_t>(payloadSize),
                             temporaryDirectory, extractionError)) {
      NeoRFDeleteTree(temporaryDirectory);
      NeoRFFail(L"NeoRF 启动失败：首次运行解压失败。\n" + extractionError);
    }
    DWORD markerError = ERROR_SUCCESS;
    if (!NeoRFWriteFile(NeoRFJoinPath(temporaryDirectory, L".neorf-ready"),
                        reinterpret_cast<const BYTE*>(runtimeId.c_str()),
                        runtimeId.size() * sizeof(wchar_t), markerError)) {
      NeoRFDeleteTree(temporaryDirectory);
      NeoRFFail(L"NeoRF 启动失败：无法写入运行缓存标记。\n" +
                NeoRFErrorMessage(markerError));
    }
    if (!MoveFileExW(temporaryDirectory.c_str(), runtimeDirectory.c_str(), 0)) {
      const DWORD moveError = GetLastError();
      if (NeoRFFileExists(markerPath) && NeoRFFileExists(applicationPath)) {
        NeoRFDeleteTree(temporaryDirectory);
      } else {
        NeoRFDeleteTree(runtimeDirectory);
        if (!MoveFileExW(temporaryDirectory.c_str(), runtimeDirectory.c_str(),
                         0)) {
          NeoRFDeleteTree(temporaryDirectory);
          NeoRFFail(L"NeoRF 启动失败：无法就绪运行缓存。\n" +
                    NeoRFErrorMessage(moveError));
        }
      }
    }
  }

  NeoRFCleanupRuntime(cacheRoot, runtimeId);

  wchar_t existingHome[8] = {};
  if (GetEnvironmentVariableW(L"NEORF_HOME", existingHome,
                              static_cast<DWORD>(std::size(existingHome))) ==
      0) {
    SetEnvironmentVariableW(L"NEORF_HOME", launcherDirectory.c_str());
  }

  std::wstring commandLine = L"\"" + applicationPath + L"\"";
  const std::wstring suffix = NeoRFCommandLineSuffix();
  if (!suffix.empty()) {
    commandLine += suffix;
  }
  std::vector<wchar_t> mutableCommandLine(commandLine.begin(),
                                          commandLine.end());
  mutableCommandLine.push_back(L'\0');

  STARTUPINFOW startup{};
  startup.cb = sizeof(startup);
  PROCESS_INFORMATION process{};
  if (!CreateProcessW(applicationPath.c_str(), mutableCommandLine.data(),
                      nullptr, nullptr, FALSE, 0, nullptr,
                      launcherDirectory.c_str(), &startup, &process)) {
    NeoRFFail(L"NeoRF 启动失败：无法启动主程序。\n" +
              NeoRFErrorMessage(GetLastError()));
  }
  CloseHandle(process.hThread);
  CloseHandle(process.hProcess);
  return 0;
}
