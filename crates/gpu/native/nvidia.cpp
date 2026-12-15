#include "read.hpp"
#include <cstddef>
#include <cstdio>
#include <cstring>

// C ABI projections of public query results. No driver SDK or import library needed.
namespace {
struct Pci {
    char legacy[16];
    u32 domain, bus, device, id, subsystem;
    char address[32];
};
struct Util {
    u32 gpu, memory;
};
struct Memory {
    u64 total, free, used;
};
struct Client {
    u32 pid;
    u64 bytes;
    u32 gpuInstance, computeInstance;
};
static_assert(sizeof(Pci) == 68 && sizeof(Client) == 24);
State nv(int r) {
    switch (r) {
    case 0:
        return ok;
    case 3:
    case 13:
        return unsupported;
    case 4:
        return denied;
    case 15:
        return gone;
    case 1:
    case 6:
    case 9:
    case 12:
    case 18:
        return unavailable;
    default:
        return failed;
    }
}
struct Nvml {
    Library lib{L"nvml.dll"};
    using Exit = int (*)();
    Exit shutdown = lib.find<Exit>("nvmlShutdown");
    template <class... Args> State get(const char *name, Args... args) const {
        auto fn = lib.find<int (*)(Args...)>(name);
        auto state = fn ? nv(fn(args...)) : unsupported;
        // A lost device invalidates native handles. Never keep issuing queries into a reset.
        if (state == gone)
            throw gone;
        return state;
    }
    Nvml() {
        if (!shutdown)
            throw unsupported;
        auto q = get("nvmlInit_v2");
        if (q != ok)
            throw q;
    }
    ~Nvml() { shutdown(); }
    void clients(Sink &s, Handle device, const char *api) const {
        Client list[256]{};
        u32 n = 256;
        u64 before = now();
        auto q = get(api, device, &n, list);
        s.put(string(api) + ".count", "processes", q, n, "Driver client list length, capped at 256");
        if (q != ok)
            return;
        if (n > 256)
            throw exhausted;
        u32 skipped = 0;
        std::set<u32> seen;
        for (u32 i = 0; i < n; ++i) {
            auto &c = list[i];
            Process p(c.pid, before);
            if (!p.birth || !seen.insert(c.pid).second) {
                ++skipped;
                continue;
            }
            s.put(string(api) + ".usedGpuMemory", "B", c.bytes == UINT64_MAX ? unavailable : ok,
                  double(c.bytes),
                  "Per client graphics or compute memory. WDDM sentinel excluded. Lists may overlap.",
                  {}, c.pid, p.birth);
        }
        s.put(string(api) + ".unresolved", "entries", ok, skipped,
              "Unresolved or duplicate client identities");
    }
    void device(Sink &s, Handle h) const {
        char driver[128]{};
        auto q = get("nvmlSystemGetDriverVersion", driver, 128u);
        s.info("nvmlSystemGetDriverVersion", q, string(driver, strnlen_s(driver, 128)),
               "NVIDIA driver version");
        Util u{};
        q = get("nvmlDeviceGetUtilizationRates", h, &u);
        s.put("nvmlDeviceGetUtilizationRates.gpu", "%", q, u.gpu,
              "Driver sample fraction with kernels running");
        s.put("nvmlDeviceGetUtilizationRates.memory", "%", q, u.memory,
              "Driver sample fraction with memory reads or writes");
        Memory m{};
        q = get("nvmlDeviceGetMemoryInfo", h, &m);
        if (q == ok && (m.used > m.total || m.free > m.total))
            q = invalid;
        s.put("nvmlDeviceGetMemoryInfo.total", "B", q, double(m.total), "Framebuffer capacity");
        s.put("nvmlDeviceGetMemoryInfo.used", "B", q, double(m.used),
              "Framebuffer allocation including driver reservation");
        s.put("nvmlDeviceGetMemoryInfo.free", "B", q, double(m.free), "Free framebuffer");
        auto indexed = [&](const char *api, u32 index, const char *unit, const char *desc) {
            u32 x = 0;
            auto state = get(api, h, index, &x);
            s.put(string(api) + "[" + to_string(index) + "]", unit, state, x, desc);
        };
        indexed("nvmlDeviceGetClockInfo", 0, "MHz", "Graphics clock");
        indexed("nvmlDeviceGetClockInfo", 1, "MHz", "SM compute clock");
        indexed("nvmlDeviceGetClockInfo", 2, "MHz", "Memory clock");
        indexed("nvmlDeviceGetClockInfo", 3, "MHz", "Video clock");
        indexed("nvmlDeviceGetTemperature", 0, "C", "GPU temperature");
        indexed("nvmlDeviceGetTemperatureThreshold", 3, "C", "Driver GPU maximum threshold");
        indexed("nvmlDeviceGetPcieThroughput", 0, "KB/s", "PCIe TX driver sample");
        indexed("nvmlDeviceGetPcieThroughput", 1, "KB/s", "PCIe RX driver sample");
        auto gauge = [&](const char *api, const char *unit, const char *desc) {
            u32 x = 0;
            auto state = get(api, h, &x);
            s.put(api, unit, state, x, desc);
        };
        gauge("nvmlDeviceGetPowerUsage", "mW",
              "Driver reported device power, architecture dependent averaging. No independent rail "
              "validation.");
        gauge("nvmlDeviceGetPcieSpeed", "Mbps", "Current PCIe link speed");
        u32 maxCode = 0;
        q = get("nvmlDeviceGetPcieLinkMaxSpeed", h, &maxCode);
        s.info("nvmlDeviceGetPcieLinkMaxSpeed", q, to_string(maxCode),
               "NVML_PCIE_LINK_MAX_SPEED constant, raw code");
        u32 lower = 0, upper = 0;
        q = get("nvmlDeviceGetPowerManagementLimitConstraints", h, &lower, &upper);
        if (q == ok && lower > upper)
            q = invalid;
        s.put("nvmlDeviceGetPowerManagementLimitConstraints.min", "mW", q, lower,
              "Reported minimum configurable limit, not consumption");
        s.put("nvmlDeviceGetPowerManagementLimitConstraints.max", "mW", q, upper,
              "Reported maximum configurable limit, not consumption");
        u64 mask = 0;
        q = get("nvmlDeviceGetSupportedClocksEventReasons", h, &mask);
        s.info("nvmlDeviceGetSupportedClocksEventReasons", q, to_string(mask),
               "Supported reason bits, separate from current limit flags");
        u32 sessions = 0, fps = 0, latency = 0;
        q = get("nvmlDeviceGetEncoderStats", h, &sessions, &fps, &latency);
        s.put("nvmlDeviceGetEncoderStats.sessionCount", "sessions", q, sessions,
              "Active encoder sessions");
        if (q == ok && !sessions)
            q = unavailable;
        s.put("nvmlDeviceGetEncoderStats.averageFps", "frames/s", q, fps,
              "Encoder sessions trailing average, not display or inference rate");
        s.put("nvmlDeviceGetEncoderStats.averageLatency", "us/encode", q, latency,
              "Average encode latency across active sessions");
        Memory bar{};
        q = get("nvmlDeviceGetBAR1MemoryInfo", h, &bar);
        if (q == ok && (bar.free > bar.total || bar.used > bar.total))
            q = invalid;
        s.put("nvmlDeviceGetBAR1MemoryInfo.bar1Total", "B", q, double(bar.total),
              "BAR1 aperture capacity, distinct from framebuffer");
        s.put("nvmlDeviceGetBAR1MemoryInfo.bar1Used", "B", q, double(bar.used),
              "Mapped BAR1 space, not additional VRAM");
        gauge("nvmlDeviceGetPowerManagementLimit", "mW", "Configured power limit");
        gauge("nvmlDeviceGetEnforcedPowerLimit", "mW", "Enforced power limit");
        gauge("nvmlDeviceGetPowerManagementDefaultLimit", "mW", "Default power limit");
        gauge("nvmlDeviceGetCurrPcieLinkGeneration", "generation", "Negotiated PCIe generation");
        gauge("nvmlDeviceGetCurrPcieLinkWidth", "lanes", "Negotiated PCIe width");
        gauge("nvmlDeviceGetMaxPcieLinkGeneration", "generation", "Maximum PCIe generation");
        gauge("nvmlDeviceGetMaxPcieLinkWidth", "lanes", "Maximum PCIe width");
        u32 x = 0;
        q = get("nvmlDeviceGetPerformanceState", h, &x);
        s.info("nvmlDeviceGetPerformanceState", q, x == 32 ? "unknown" : "P" + to_string(x),
               "Current P-state");
        q = get("nvmlDeviceGetPcieReplayCounter", h, &x);
        s.count("nvmlDeviceGetPcieReplayCounter", "replays", q, x, "PCIe replays since reset");
        u64 value = 0;
        q = get("nvmlDeviceGetTotalEnergyConsumption", h, &value);
        s.count("nvmlDeviceGetTotalEnergyConsumption", "mJ", q, value,
                "Cumulative device energy since driver load");
        for (auto api :
             {"nvmlDeviceGetCurrentClocksEventReasons", "nvmlDeviceGetCurrentClocksThrottleReasons"}) {
            q = get(api, h, &value);
            s.info(api, q, to_string(value),
                   "Unsigned clock limitation bit mask, including unknown bits");
            if (q != unsupported)
                break;
        }
        for (auto api : {"nvmlDeviceGetEncoderUtilization", "nvmlDeviceGetDecoderUtilization"}) {
            u32 period = 0;
            q = get(api, h, &x, &period);
            s.put(api, "%", q, x, "Codec utilization over returned sample period", {}, 0, 0,
                  q == ok ? period : 0);
        }
        for (u32 e : {0u, 1u}) {
            q = get("nvmlDeviceGetTotalEccErrors", h, e, 0u, &value);
            s.count("nvmlDeviceGetTotalEccErrors[" + to_string(e) + ",0]", "errors", q, value,
                    e ? "Volatile uncorrected ECC errors" : "Volatile corrected ECC errors");
        }
        clients(s, h, "nvmlDeviceGetGraphicsRunningProcesses_v3");
        clients(s, h, "nvmlDeviceGetComputeRunningProcesses_v3");
    }
};
} // namespace
// Qualification only. Each run stops at one boundary, with no sensor or client calls.
void nvml_boundary(int stage) {
    if (stage < 0 || stage > 3)
        throw invalid;
    if (stage == 0) {
        Library load{L"nvml.dll"};
        return;
    }
    Nvml lib;
    if (stage == 1)
        return;
    u32 count = 0;
    auto q = lib.get("nvmlDeviceGetCount_v2", &count);
    if (q != ok)
        throw q;
    if (count != 1)
        throw unavailable; // Never choose between several possible targets by index.
    if (stage == 2)
        return;
    Handle device = nullptr;
    q = lib.get("nvmlDeviceGetHandleByIndex_v2", 0u, &device);
    if (q != ok || !device)
        throw q == ok ? unavailable : q;
}
void nvml(Sink &s) {
    Nvml lib;
    u32 n = 0;
    auto q = lib.get("nvmlDeviceGetCount_v2", &n);
    if (q != ok)
        throw q;
    if (n > 64)
        throw exhausted;
    std::vector<std::pair<Handle, string>> devices;
    State last = unavailable;
    for (u32 i = 0; i < n; ++i) {
        s.check();
        Handle h = nullptr;
        last = lib.get("nvmlDeviceGetHandleByIndex_v2", i, &h);
        if (last != ok || !h)
            continue;
        Pci p{};
        last = lib.get("nvmlDeviceGetPciInfo_v3", h, &p);
        unsigned fn = 0;
        p.address[31] = 0;
        if (last != ok || sscanf_s(p.address, "%*x:%*x:%*x.%x", &fn) != 1)
            continue;
        s.key = pci(0x10de, p.domain, p.bus, p.device, fn);
        char name[128]{};
        q = lib.get("nvmlDeviceGetName", h, name, 128u);
        s.label = q == ok ? string(name, strnlen_s(name, 128)) : "NVIDIA GPU";
        s.info("nvmlDeviceGetPciInfo_v3.busId", ok, p.address, "PCI domain:bus:device.function");
        lib.device(s, h);
        for (const auto &peer : devices) {
            u32 ancestor = 0;
            auto state = lib.get("nvmlDeviceGetTopologyCommonAncestor", h, peer.first, &ancestor);
            s.info("nvmlDeviceGetTopologyCommonAncestor." + peer.second, state, to_string(ancestor),
                   "NVML topology level to peer");
        }
        devices.emplace_back(h, s.key);
    }
    if (n && devices.empty())
        throw last == ok ? unavailable : last;
}
namespace {
// Public nvapi_interface.h entry IDs, restricted to documented read functions.
struct Api {
    Library dll{L"nvapi64.dll"};
    using Query = void *(*)(u32);
    Query find = dll.find<Query>("nvapi_QueryInterface");
    using Exit = int (*)();
    Exit unload = nullptr;
    template <class... Args> State read(u32 id, Args... args) const {
        auto fn = reinterpret_cast<int (*)(Args...)>(find(id));
        if (!fn)
            return unsupported;
        switch (fn(args...)) {
        case 0:
            return ok;
        case -3:
        case -9:
        case -104:
            return unsupported;
        case -175:
            return denied;
        case -10:
            throw gone;
        case -2:
        case -4:
        case -6:
            return unavailable;
        default:
            return failed;
        }
    }
    Api() {
        if (!find || !(unload = reinterpret_cast<Exit>(find(0xd22bdd7e))))
            throw unsupported;
        auto q = read(0x0150e828);
        if (q != ok)
            throw q;
    }
    ~Api() { unload(); }
};
struct Thermal {
    u32 version, count;
    struct {
        int controller, min, max, current, target;
    } sensors[3];
};
struct Voltage {
    u32 domain, flags, uv;
    int delta[3];
};
struct Performance {
    u32 version, flags, count, clocks, voltages;
    struct {
        u32 id, flags, clockEntries[8][11];
        Voltage base[4];
    } states[16];
    u32 extra;
    Voltage table[4];
};
static_assert(sizeof(Thermal) == 68 && sizeof(Performance) == 7416);
} // namespace
void nvapi(Sink &s) {
    Api api;
    Handle handles[64]{};
    u32 n = 0;
    auto q = api.read(0xe5ac921f, handles, &n);
    if (q != ok)
        throw q;
    if (n > 64)
        throw exhausted;
    for (u32 i = 0; i < n; ++i) {
        s.check();
        Handle h = handles[i];
        LUID id{};
        q = api.read(0x0ff07fde, h, &id);
        if (q != ok)
            continue;
        s.key = luid(id);
        char name[64]{}, branch[64]{}, bios[64]{};
        q = api.read(0xceee8e9f, h, name);
        s.label = q == ok ? string(name, strnlen_s(name, 64)) : "NVIDIA GPU";
        u32 x = 0;
        q = api.read(0x2926aaad, &x, branch);
        s.info("NvAPI_SYS_GetDriverAndBranchVersion", q,
               to_string(x) + " " + string(branch, strnlen_s(branch, 64)),
               "Raw driver build and branch");
        q = api.read(0xa561fd7d, h, bios);
        s.info("NvAPI_GPU_GetVbiosVersionString", q, string(bios, strnlen_s(bios, 64)),
               "Video BIOS version");
        auto read = [&](u32 code, const char *key, const char *unit, const char *note) {
            u32 v = 0;
            auto state = api.read(code, h, &v);
            s.put(key, unit, state, v, note);
        };
        read(0xc7026a87, "NvAPI_GPU_GetGpuCoreCount", "cores", "GPU core count");
        read(0x7975c581, "NvAPI_GPU_GetRamBusWidth", "bits", "Physical memory bus width");
        read(0x5f608315, "NvAPI_GPU_GetTachReading", "rpm", "GPU fan tachometer");
        read(0x1be0b8e5, "NvAPI_GPU_GetBusId", "id", "PCI bus");
        read(0x2a0a350f, "NvAPI_GPU_GetBusSlotId", "id", "Bus slot");
        q = api.read(0x927da4f6, h, &x);
        s.info("NvAPI_GPU_GetCurrentPstate", q, to_string(x), "Driver performance state ID");
        u32 displays = 0;
        q = api.read(0x0078dba2, h, static_cast<void *>(nullptr), &displays, 0u);
        s.put("NvAPI_GPU_GetConnectedDisplayIds", "targets", q, displays,
              "Connected displays from driver cache, including inactive");
        Thermal thermal{};
        thermal.version = (2u << 16) | sizeof(thermal);
        q = api.read(0xe3640a56, h, 15u, &thermal);
        s.put("NvAPI_GPU_GetThermalSettings.count", "sensors", q, thermal.count,
              "Reported thermal sensors");
        for (u32 j = 0; q == ok && j < std::min(thermal.count, 3u); ++j) {
            auto &v = thermal.sensors[j];
            s.put("NvAPI_GPU_GetThermalSettings.sensor[" + to_string(j) + "].currentTemp", "C", ok,
                  v.current,
                  "Thermal target " + to_string(v.target) + " controller " + to_string(v.controller));
        }
        Performance perf{};
        perf.version = (3u << 16) | sizeof(perf);
        q = api.read(0x6ff81213, h, &perf);
        s.put("NvAPI_GPU_GetPstates20.numBaseVoltages", "domains", q, perf.voltages,
              "Voltage domains per performance state");
        for (u32 j = 0; q == ok && j < std::min(perf.count, 16u); ++j) {
            auto &p = perf.states[j];
            for (u32 k = 0; k < std::min(perf.voltages, 4u); ++k) {
                auto &v = p.base[k];
                s.put("NvAPI_GPU_GetPstates20.P" + to_string(p.id) + ".base[" + to_string(k) +
                          "].volt_uV",
                      "uV", v.uv ? ok : unavailable, v.uv,
                      "Configured base voltage for domain " + to_string(v.domain) +
                          ", no live rail reading");
            }
        }
    }
}

// Explicit PCI-targeted power and GPU temperature path. No count, index, name, utilization,
// limit, client, topology or tuning functions are resolved by this entry point.
void require_power_owner();
namespace {
struct PowerReading {
    u32 packed, mw;
    char driver[128];
    u64 observed;
    u32 temperature;
    State temperature_state;
    u64 temperature_observed;
};
static_assert(sizeof(PowerReading) == 160 && offsetof(PowerReading, observed) == 136 &&
              offsetof(PowerReading, temperature) == 144 && offsetof(PowerReading, temperature_state) == 148 &&
              offsetof(PowerReading, temperature_observed) == 152);

struct PowerSession {
    Library dll{L"nvml.dll"};
    using Exit = int (*)();
    Exit stop = dll.find<Exit>("nvmlShutdown");
    bool open = false;
    ~PowerSession() {
        if (open)
            stop();
    }
    template <class... Args> void query(const char *name, Args... args) {
        require_power_owner();
        auto fn = dll.find<int (*)(Args...)>(name);
        if (!fn)
            throw unsupported;
        State q = nv(fn(args...));
        require_power_owner();
        if (q != ok)
            throw q;
    }
    void init() {
        if (!stop)
            throw unsupported;
        require_power_owner();
        auto fn = dll.find<Exit>("nvmlInit_v2");
        if (!fn)
            throw unsupported;
        State q = nv(fn());
        open = q == ok;
        require_power_owner();
        if (!open)
            throw q;
    }
    void gpu_temperature(Handle device, PowerReading &value) {
        // Same compatibility symbol and NVML_TEMPERATURE_GPU selector as the full reader.
        auto read = dll.find<int (*)(Handle, unsigned, u32 *)>("nvmlDeviceGetTemperature");
        value.temperature_state = unsupported;
        if (!read)
            return;
        u32 degrees = 0;
        require_power_owner();
        State q = nv(read(device, 0u, &degrees));
        const u64 observed = now() / 10 - 11644473600000000ULL;
        require_power_owner();
        // Only explicit sensor exclusions are optional. Lost/reset devices,
        // driver errors and ownership failures invalidate the whole visit.
        if (q != ok && q != unsupported && q != denied)
            throw q;
        value.temperature_state = q;
        if (q == ok) {
            value.temperature = degrees;
            value.temperature_observed = observed;
        }
    }
    void close() {
        require_power_owner();
        open = false;
        State q = nv(stop());
        require_power_owner();
        if (q != ok)
            throw q;
    }
};
} // namespace

extern "C" int read_nvml_power(u32 bus, u32 slot, u32 function, PowerReading *out) noexcept {
    if (!out || bus > 255 || slot > 31 || function > 7)
        return invalid;
    PowerReading value{};
    try {
        require_power_owner();
        {
            PowerSession session;
            session.init();
            char address[32]{}, short_address[32]{};
            sprintf_s(address, "%08X:%02X:%02X.%X", 0u, bus, slot, function);
            sprintf_s(short_address, "%04X:%02X:%02X.%X", 0u, bus, slot, function);
            Handle device = nullptr;
            session.query("nvmlDeviceGetHandleByPciBusId_v2", static_cast<const char *>(address), &device);
            if (!device)
                throw unavailable;
            Pci p{};
            session.query("nvmlDeviceGetPciInfo_v3", device, &p);
            if (p.domain != 0 || p.bus != bus || p.device != slot || p.address[31] != 0 ||
                (_stricmp(address, p.address) && _stricmp(short_address, p.address)) ||
                (p.id & 65535) != 0x10de || !(p.id >> 16) || (p.id >> 16) == 65535)
                throw invalid;
            value.packed = p.id;
            session.query("nvmlSystemGetDriverVersion", value.driver, 128u);
            if (!value.driver[0] || value.driver[127])
                throw invalid;
            require_power_owner();
            auto watts = session.dll.find<int (*)(Handle, u32 *)>("nvmlDeviceGetPowerUsage");
            if (!watts)
                throw unsupported;
            State q = nv(watts(device, &value.mw));
            // Receipt time at the API boundary, not a driver sampling timestamp.
            value.observed = now() / 10 - 11644473600000000ULL;
            require_power_owner();
            if (q != ok)
                throw q;
            if (value.mw == 0 || value.mw == UINT32_MAX)
                throw unavailable;
            session.gpu_temperature(device, value);
            session.close();
        }
        require_power_owner();
        *out = value;
        return ok;
    } catch (State q) {
        try {
            require_power_owner();
        } catch (...) {
            return conflict;
        }
        return q;
    } catch (...) {
        return failed;
    }
}
