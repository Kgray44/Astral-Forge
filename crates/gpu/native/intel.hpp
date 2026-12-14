#pragma once
#include "read.hpp"

namespace {
// IGCL 1.x public layouts, x64 Windows. Use version zero property fields only.
struct Init {
    u32 size;
    uint8_t version;
    u32 app, flags, supported;
    GUID uid;
};
struct Properties {
    u32 size;
    uint8_t version;
    void *id;
    u32 bytes, type, flags;
    u64 driver, firmware[3];
    u32 vendor, device, revision, eus, subSlices, slices;
    char name[100];
    u32 graphics, frequency;
    uint16_t subsystem, subVendor;
    uint8_t bdf[3];
    u32 xe;
    char reserved[108];
};
struct Energy {
    u32 size;
    uint8_t version;
    u64 energy, timestamp;
};
struct Frequency {
    u32 size;
    uint8_t version;
    double volts, request, tdp, efficient, actual;
    u32 reasons;
};
static_assert(sizeof(Properties) == 320 && sizeof(Init) == 36 && sizeof(Frequency) == 56);
State ig(int r) {
    switch (r) {
    case 0:
        return ok;
    case 0x40000003:
        return gone;
    case 0x40000006:
        return denied;
    case 0x40000007:
    case 0x40000008:
        return unavailable;
    case 0x40000009:
    case 0x4000000a:
        return unsupported;
    default:
        return failed;
    }
}
} // namespace
template <typename Resolver> static void readIntel(Sink &s, const Resolver &lib) {
    auto init = lib.template find<int (*)(Init *, Handle *)>("ctlInit");
    struct Session {
        int (*close)(Handle);
        Handle h = nullptr;
        ~Session() {
            if (h)
                close(h);
        }
    } ctx{lib.template find<int (*)(Handle)>("ctlClose")};
    auto props = lib.template find<int (*)(Handle, Properties *)>("ctlGetDeviceProperties");
    if (!init || !ctx.close || !props)
        throw unsupported;
    Init args{sizeof(Init), 0, 1u << 16, 1}; // Level Zero instrumentation
    auto q = ig(init(&args, &ctx.h));
    if (q != ok)
        throw q;
    auto enumerate = [&](Handle parent, const char *name, auto visit) {
        auto fn = lib.template find<int (*)(Handle, u32 *, Handle *)>(name);
        Handle handles[64]{};
        u32 n = 0;
        auto state = fn ? ig(fn(parent, &n, nullptr)) : unsupported;
        if (n > 64)
            throw exhausted;
        if (state == ok && n)
            state = ig(fn(parent, &n, handles));
        if (n > 64)
            throw exhausted;
        if (parent != ctx.h)
            s.put(name, "domains", state, n, "Enumerated hardware domains");
        if (state == ok)
            for (u32 j = 0; j < n; ++j) {
                s.check();
                if (handles[j])
                    visit(handles[j], "[" + to_string(j) + "]");
            }
        return state;
    };
    q = enumerate(ctx.h, "ctlEnumerateDevices", [&](Handle device, const string &) {
        LUID id{};
        Properties p{sizeof(p), 0, &id, sizeof(id)};
        auto state = ig(props(device, &p));
        if (state != ok || p.type != 1 || p.vendor != 0x8086 || (!id.HighPart && !id.LowPart))
            return;
        s.key = luid(id);
        s.label = string(p.name, strnlen_s(p.name, 100));
        s.info("ctlGetDeviceProperties.driver_version", p.driver ? ok : unavailable, to_string(p.driver),
               "Intel driver version packed as unsigned decimal");
        enumerate(device, "ctlEnumTemperatureSensors", [&](Handle h, const string &index) {
            auto fn = lib.template find<int (*)(Handle, double *)>("ctlTemperatureGetState");
            double t = 0;
            auto r = fn ? ig(fn(h, &t)) : unsupported;
            s.put("ctlTemperatureGetState" + index, "C", r, t,
                  "Temperature sensor in IGCL enumeration order");
        });
        enumerate(device, "ctlEnumPowerDomains", [&](Handle h, const string &index) {
            auto fn = lib.template find<int (*)(Handle, Energy *)>("ctlPowerGetEnergyCounter");
            Energy e{sizeof(e)};
            auto r = fn ? ig(fn(h, &e)) : unsupported;
            s.count("ctlPowerGetEnergyCounter" + index + ".energy", "uJ", r, e.energy,
                    "Cumulative domain energy");
        });
        enumerate(device, "ctlEnumFrequencyDomains", [&](Handle h, const string &index) {
            auto fn = lib.template find<int (*)(Handle, Frequency *)>("ctlFrequencyGetState");
            Frequency f{sizeof(f)};
            auto r = fn ? ig(fn(h, &f)) : unsupported;
            s.put("ctlFrequencyGetState" + index + ".actual", "MHz",
                  r == ok && f.actual < 0 ? unavailable : r, f.actual, "Resolved frequency");
            s.put("ctlFrequencyGetState" + index + ".currentVoltage", "V",
                  r == ok && f.volts < 0 ? unavailable : r, f.volts, "Domain voltage");
            s.info("ctlFrequencyGetState" + index + ".throttleReasons", r, to_string(f.reasons),
                   "Frequency throttle mask");
        });
    });
    if (q != ok)
        throw q;
}
