#include "read.hpp"

namespace {
struct Adapter {
    int size, index;
    char udid[256];
    int bus, slot, function, vendor;
    char name[256], display[256];
    int present, exists;
    char paths[3][256];
    int osIndex;
};
struct Log {
    int size;
    struct {
        int supported, value;
    } sensor[256];
};
State amd(int r) {
    switch (r) {
    case 0:
        return ok;
    case -5:
        throw gone;
    case -8:
    case -22:
        return unsupported;
    case -23:
        return denied;
    case -10:
    case -12:
    case -25:
    case -26:
    case -27:
        return unavailable;
    default:
        return failed;
    }
}
void *allocate(int size) { return size > 0 && size <= 1024 * 1024 ? malloc(size) : nullptr; }
struct Context {
    int (*close)(Handle);
    Handle h = nullptr;
    ~Context() {
        if (h)
            close(h);
    }
};
} // namespace

void adl(Sink &s) {
    Library lib(L"atiadlxx.dll");
    auto create = lib.find<int (*)(void *(*)(int), int, Handle *)>("ADL2_Main_Control_Create");
    Context ctx{lib.find<int (*)(Handle)>("ADL2_Main_Control_Destroy")};
    auto count = lib.find<int (*)(Handle, int *)>("ADL2_Adapter_NumberOfAdapters_Get");
    auto info = lib.find<int (*)(Handle, Adapter *, int)>("ADL2_Adapter_AdapterInfo_Get");
    auto read = lib.find<int (*)(Handle, int, Log *)>("ADL2_New_QueryPMLogData_Get");
    if (!create || !ctx.close || !count || !info)
        throw unsupported;
    auto q = amd(create(allocate, 1, &ctx.h));
    if (q != ok)
        throw q;
    int n = 0;
    q = amd(count(ctx.h, &n));
    if (q != ok)
        throw q;
    if (n < 0 || n > 128)
        throw exhausted;
    if (!n)
        return;
    std::vector<Adapter> devices(n);
    for (auto &a : devices)
        a.size = sizeof(Adapter);
    q = amd(info(ctx.h, devices.data(), int(n * sizeof(Adapter))));
    if (q != ok)
        throw q;
    std::set<string> seen;
    for (auto &a : devices) {
        s.check();
        // ADL also returns non-AMD display adapters. Some versions encode 1002 as decimal.
        if ((a.vendor != 0x1002 && a.vendor != 1002) || a.bus < 0 || a.slot < 0 || a.function < 0 ||
            !a.present)
            continue;
        s.key = pci(0x1002, 0, a.bus, a.slot, a.function);
        if (!seen.insert(s.key).second)
            continue;
        s.label = string(a.name, strnlen_s(a.name, 256));
        s.info("ADL2_Adapter_AdapterInfo_Get", ok,
               to_string(a.bus) + "." + to_string(a.slot) + "." + to_string(a.function),
               "PCI bus.device.function");
        Log data{};
        data.size = sizeof(data);
        q = read ? amd(read(ctx.h, a.index, &data)) : unsupported;
        struct Field {
            int index;
            const char *key;
            const char *unit;
            const char *note;
        };
        static const Field fields[] = {
            {1, "CLK_GFXCLK", "MHz", "Graphics clock"},
            {2, "CLK_MEMCLK", "MHz", "Memory clock"},
            {8, "TEMPERATURE_EDGE", "C", "Die edge temperature"},
            {14, "FAN_RPM", "rpm", "Fan speed"},
            {19, "INFO_ACTIVITY_GFX", "%", "Graphics activity"},
            {20, "INFO_ACTIVITY_MEM", "%", "Memory activity"},
            {21, "GFX_VOLTAGE", "mV", "Graphics voltage"},
            {23, "ASIC_POWER", "W",
             "Driver ASIC power report, may include other APU domains, no independent rail validation"},
            {15, "FAN_PERCENTAGE", "%", "Driver fan speed ratio"},
            {35, "THROTTLER_STATUS", "mask", "Raw throttle mask in previous sampling period"},
            {27, "TEMPERATURE_HOTSPOT", "C", "Die hot spot"},
            {41, "BUS_LANES", "lanes", "PCIe lanes"}};
        for (auto &f : fields) {
            auto v = data.sensor[f.index];
            auto state = q != ok ? q : !v.supported ? unsupported : v.value < 0 ? invalid : ok;
            if (f.index == 35) {
                s.info(string("ADL2_New_QueryPMLogData_Get.PMLOG_") + f.key,
                       q != ok       ? q
                       : v.supported ? ok
                                     : unsupported,
                       to_string(u32(v.value)), f.note);
                continue;
            }
            s.put(string("ADL2_New_QueryPMLogData_Get.PMLOG_") + f.key, f.unit, state, v.value, f.note);
        }
    }
}

#include "intel.hpp"
void intel(Sink &s) {
    Library lib(L"ControlLib.dll");
    readIntel(s, lib);
}
