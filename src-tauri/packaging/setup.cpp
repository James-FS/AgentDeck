#include <windows.h>
#include <shlobj.h>
#include <bcrypt.h>
#include <vector>
#pragma comment(lib, "bcrypt.lib")
#pragma comment(lib, "user32.lib")
#include <filesystem>
#include <iostream>
#include <stdexcept>
#include <string>
#include <string_view>
#include <system_error>

namespace fs = std::filesystem;

[[noreturn]] void win32Error(const char* operation, DWORD error) {
    throw std::system_error(static_cast<int>(error), std::system_category(), operation);
}

fs::path installDirectory() {
    PWSTR localData = nullptr;
    const HRESULT result = SHGetKnownFolderPath(FOLDERID_LocalAppData, 0, nullptr, &localData);
    if (FAILED(result)) {
        throw std::runtime_error("Could not resolve Windows Local AppData");
    }
    const fs::path directory(localData);
    CoTaskMemFree(localData);
    return directory / L"Programs" / L"AgentDeck";
}

std::wstring fileDigest(const fs::path& path);

void install(const fs::path& directory, std::wstring_view previous = {}) {
    const HRSRC resource = FindResourceW(nullptr, MAKEINTRESOURCEW(101), MAKEINTRESOURCEW(10));
    if (!resource) win32Error("Find installer payload", GetLastError());
    const HGLOBAL loaded = LoadResource(nullptr, resource);
    if (!loaded) win32Error("Load installer payload", GetLastError());
    const DWORD size = SizeofResource(nullptr, resource);
    if (!size) win32Error("Size installer payload", GetLastError());
    const void* bytes = LockResource(loaded);
    if (!bytes) throw std::runtime_error("Could not read installer payload");

    fs::create_directories(directory);
    const fs::path destination = directory / L"AgentDeck.exe";
    wchar_t temporary[MAX_PATH];
    if (!GetTempFileNameW(directory.c_str(), L"agd", 0, temporary)) {
        win32Error("Create temporary install file", GetLastError());
    }
    try {
        const HANDLE file = CreateFileW(temporary, GENERIC_WRITE, 0, nullptr, TRUNCATE_EXISTING,
                                        FILE_ATTRIBUTE_NORMAL, nullptr);
        if (file == INVALID_HANDLE_VALUE) win32Error("Open temporary install file", GetLastError());
        DWORD written = 0;
        const BOOL ok = WriteFile(file, bytes, size, &written, nullptr);
        const DWORD writeError = ok ? ERROR_WRITE_FAULT : GetLastError();
        const BOOL flushed = FlushFileBuffers(file);
        CloseHandle(file);
        if (!flushed) throw std::runtime_error("Could not flush payload");
        if (!ok || written != size) win32Error("Write installer payload", writeError);
        if (!previous.empty() && fileDigest(destination) != previous)
            throw std::runtime_error("Application changed before replacement");
        if (!MoveFileExW(temporary, destination.c_str(), MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH)) {
            win32Error("Replace AgentDeck.exe", GetLastError());
        }
    } catch (...) {
        DeleteFileW(temporary);
        throw;
    }
    std::wcout << L"Installed " << destination.native() << L'\n';
}


// The signed setup lives beside the running executable in both distributions.
struct Handle {
    HANDLE value;
    explicit Handle(HANDLE h) : value(h) {
        if (!h || h == INVALID_HANDLE_VALUE) win32Error("Open update handle", GetLastError());
    }
    Handle(const Handle&) = delete;
    ~Handle() { CloseHandle(value); }
};

std::wstring digest(const void* data, DWORD size) {
    unsigned char hash[32];
    if (BCryptHash(BCRYPT_SHA256_ALG_HANDLE, nullptr, 0,
                   (PUCHAR)data, size, hash, sizeof(hash)) < 0)
        throw std::runtime_error("SHA-256 calculation failed");
    std::wstring result;
    for (auto b : hash) {
        result += L"0123456789abcdef"[b >> 4];
        result += L"0123456789abcdef"[b & 15];
    }
    return result;
}

std::wstring fileDigest(const fs::path& path) {
    Handle file(CreateFileW(path.c_str(), GENERIC_READ, FILE_SHARE_READ, nullptr, OPEN_EXISTING,
                            FILE_FLAG_OPEN_REPARSE_POINT, nullptr));
    BY_HANDLE_FILE_INFORMATION info{};
    if (!GetFileInformationByHandle(file.value, &info) || info.nNumberOfLinks != 1 ||
        (info.dwFileAttributes & (FILE_ATTRIBUTE_REPARSE_POINT | FILE_ATTRIBUTE_DIRECTORY)) ||
        info.nFileSizeHigh || !info.nFileSizeLow || info.nFileSizeLow > 256 * 1024 * 1024)
        throw std::runtime_error("Invalid update file");
    std::vector<unsigned char> bytes(info.nFileSizeLow);
    DWORD read = 0;
    if (!ReadFile(file.value, bytes.data(), info.nFileSizeLow, &read, nullptr) || read != info.nFileSizeLow)
        throw std::runtime_error("Incomplete update file");
    return digest(bytes.data(), read);
}

void start(const fs::path& app, const std::wstring& args, bool probe) {
    std::wstring command = L"\"" + app.wstring() + L"\"" + args;
    STARTUPINFOW startup{sizeof(startup)};
    PROCESS_INFORMATION child{};
    if (!CreateProcessW(app.c_str(), command.data(), nullptr, nullptr, FALSE, 0, nullptr,
                        app.parent_path().c_str(), &startup, &child))
        win32Error("Start updated application", GetLastError());
    Handle process(child.hProcess), thread(child.hThread);
    if (probe) {
        DWORD code;
        if (WaitForSingleObject(process.value, 15000) != WAIT_OBJECT_0 ||
            !GetExitCodeProcess(process.value, &code) || code != 0)
            throw std::runtime_error("Application version check failed");
    }
}

void update(DWORD pid, std::wstring_view previous, const std::wstring& version) {
    if (version.empty() || version.find_first_not_of(L"0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ+.-") != std::wstring::npos)
        throw std::runtime_error("Invalid update version");
    Handle parent(OpenProcess(SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION, FALSE, pid));
    wchar_t image[MAX_PATH], self[MAX_PATH];
    DWORD length = MAX_PATH;
    auto n = GetModuleFileNameW(nullptr, self, MAX_PATH);
    if (!n || n >= MAX_PATH || !QueryFullProcessImageNameW(parent.value, 0, image, &length))
        win32Error("Resolve running application", GetLastError());
    const fs::path directory = fs::path(self).parent_path();
    const auto destination = directory / L"AgentDeck.exe";
    if (destination != fs::path(image)) throw std::runtime_error("Unexpected parent application");
    Handle folder(CreateFileW(directory.c_str(), FILE_READ_ATTRIBUTES, FILE_SHARE_READ | FILE_SHARE_WRITE,
                              nullptr, OPEN_EXISTING, FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT, nullptr));
    BY_HANDLE_FILE_INFORMATION info{};
    if (!GetFileInformationByHandle(folder.value, &info) || (info.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT))
        throw std::runtime_error("Unsafe update directory");
    if (WaitForSingleObject(parent.value, INFINITE) != WAIT_OBJECT_0)
        win32Error("Wait for application exit", GetLastError());
    DWORD exitCode;
    if (!GetExitCodeProcess(parent.value, &exitCode) || exitCode != 0)
        throw std::runtime_error("Application did not exit cleanly");
    const auto backup = fs::path(std::wstring(self) + L".previous");
    if (fileDigest(destination) != previous)
        throw std::runtime_error("Application changed after confirmation");
    if (!CopyFileW(destination.c_str(), backup.c_str(), TRUE)) win32Error("Backup", GetLastError());
    if (fileDigest(backup) != previous) throw std::runtime_error("Backup verification failed");
    const auto resource = FindResourceW(nullptr, MAKEINTRESOURCEW(101), MAKEINTRESOURCEW(10));
    if (!resource) win32Error("Find signed payload", GetLastError());
    auto bytes = LockResource(LoadResource(nullptr, resource));
    if (!bytes) throw std::runtime_error("Missing signed payload");
    const auto expected = digest(bytes, SizeofResource(nullptr, resource));
    install(directory, previous);
    try {
        Handle lock(CreateFileW(destination.c_str(), GENERIC_READ, FILE_SHARE_READ, nullptr,
                                OPEN_EXISTING, FILE_FLAG_OPEN_REPARSE_POINT, nullptr));
        if (fileDigest(destination) != expected) throw std::runtime_error("Installed bytes changed");
        start(destination, L" --verify-install " + version, true);
        start(destination, L"", false);
    } catch (...) {
        if (fileDigest(destination) != expected || fileDigest(backup) != previous ||
            !MoveFileExW(backup.c_str(), destination.c_str(), MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH) ||
            fileDigest(destination) != previous)
            throw std::runtime_error("Recovery required. Check the .previous backup beside the installer.");
        throw std::runtime_error("Update failed. The previous application was restored.");
    }
}


int wmain(int argc, wchar_t* argv[]) {
    try {
        if (argc == 1) {
            install(installDirectory());
        } else if (argc == 5 && std::wstring_view(argv[1]) == L"--update") {
            update(std::stoul(argv[2]), argv[3], argv[4]);
        } else if (argc == 3 && std::wstring_view(argv[1]) == L"--install-dir" &&
                   fs::path(argv[2]).is_absolute()) {
            install(argv[2]);
        } else {
            std::wcerr << L"Usage: AgentDeck-Setup.exe [--install-dir ABSOLUTE_DIRECTORY]\n";
            return 2;
        }
    } catch (const std::exception& error) {
        if (argc == 5 && GetFileType(GetStdHandle(STD_ERROR_HANDLE)) != FILE_TYPE_PIPE &&
            GetFileType(GetStdHandle(STD_ERROR_HANDLE)) != FILE_TYPE_DISK)
            MessageBoxA(nullptr, error.what(), "AgentDeck update", MB_ICONERROR);
        std::cerr << error.what() << '\n';
        return 1;
    }
}
