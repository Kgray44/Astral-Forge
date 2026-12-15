#pragma once
#define NOMINMAX
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <cstdint>
#include <string>
#include <vector>
#include <algorithm>
#include <set>
#include <stdexcept>

using std::string;
using std::to_string;
using u32 = uint32_t;
using u64 = uint64_t;
using Handle = void *;

// Only pointers valid for the duration of the synchronous callback cross into Rust.
enum State : int {
    ok,
    unsupported,
    unavailable,
    denied,
    failed,
    gone,
    invalid,
    exhausted,
    cancelled,
    conflict
};
using Emit = int (*)(void *, const char *, const char *, const char *, const char *, const char *, int,
                     double, const char *, u32, u64, u64);
struct Sink {
    void *context;
    Emit emit;
    string key, label;
    void put(const string &id, const string &unit, State q, double n, const string &note,
             const string &text = {}, u32 pid = 0, u64 birth = 0, u64 interval = 0) const {
        int result = emit(context, key.c_str(), label.c_str(), id.c_str(), unit.c_str(), note.c_str(), q,
                          n, text.c_str(), pid, birth, interval);
        if (result != ok)
            throw State(result);
    }
    void count(const string &id, const string &unit, State q, u64 n, const string &note, u32 pid = 0,
               u64 birth = 0) const {
        put(id, unit, q, 0, note, to_string(n), pid, birth);
    }
    void info(const string &id, State q, const string &value, const string &note) const {
        put(id, "enum", q, 0, note, value);
    }
    void check() const {
        int result = emit(context, nullptr, nullptr, nullptr, nullptr, nullptr, 0, 0, nullptr, 0, 0, 0);
        if (result != ok)
            throw State(result);
    }
};

struct Library {
    HMODULE dll;
    explicit Library(const wchar_t *name)
        : dll(LoadLibraryExW(name, nullptr, LOAD_LIBRARY_SEARCH_SYSTEM32)) {
        if (!dll)
            throw GetLastError() == ERROR_ACCESS_DENIED ? denied : unavailable;
    }
    Library(const Library &) = delete;
    ~Library() { FreeLibrary(dll); }
    template <class F> F find(const char *name) const {
        return reinterpret_cast<F>(GetProcAddress(dll, name));
    }
};
inline string luid(LUID id) { return "luid." + to_string((u64(u32(id.HighPart)) << 32) | id.LowPart); }
inline string pci(u32 vendor, u32 domain, u32 bus, u32 slot, u32 fn) {
    return "pci." + to_string(vendor) + "." + to_string(domain) + "." + to_string(bus) + "." +
           to_string(slot) + "." + to_string(fn);
}
// Reject recycled PIDs by comparing with a timestamp taken before enumeration.
inline u64 filetime(FILETIME f) { return (u64(f.dwHighDateTime) << 32) | f.dwLowDateTime; }
inline u64 now() {
    FILETIME t;
    GetSystemTimePreciseAsFileTime(&t);
    return filetime(t);
}
struct Process {
    HANDLE h;
    u64 birth = 0;
    explicit Process(u32 pid, u64 before)
        : h(OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | SYNCHRONIZE, FALSE, pid)) {
        // GetProcessTimes leaves the exit time undefined for live processes.
        // Only consume creation time. Check liveness on this same object, never by PID.
        FILETIME created, exited, kernel, user;
        if (h && GetProcessTimes(h, &created, &exited, &kernel, &user) &&
            filetime(created) < before && WaitForSingleObject(h, 0) == WAIT_TIMEOUT)
            birth = filetime(created);
    }
    bool current() const {
        return birth && WaitForSingleObject(h, 0) == WAIT_TIMEOUT;
    }
    Process(const Process &) = delete;
    ~Process() {
        if (h)
            CloseHandle(h);
    }
};
void nvml(Sink &);
void nvapi(Sink &);
void adl(Sink &);
void intel(Sink &);
