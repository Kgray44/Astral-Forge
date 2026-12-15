// Standalone test object. No SDK or system DLL is loaded by this fixture.
#include "intel.hpp"
namespace {
thread_local bool closed;
thread_local int api, devices[2];
int initialize(Init *in, Handle *h) {
    if (in->flags != 1 || in->app != 65536 || in->size != 36)
        return -1;
    *h = &api;
    return 0;
}
int finish(Handle h) {
    closed = h == &api;
    return 0;
}
int enumerate(Handle h, u32 *n, Handle *list) {
    *n = h == &api ? 2 : 1;
    if (list) {
        list[0] = h == &api ? &devices[0] : h;
        if (*n == 2)
            list[1] = &devices[1];
    }
    return 0;
}
int properties(Handle h, Properties *p) {
    if (p->bytes != sizeof(LUID) || p->size != 320)
        return -1;
    static_cast<LUID *>(p->id)->LowPart = h == &devices[0] ? 1 : 2;
    p->type = 1;
    p->vendor = 0x8086;
    p->driver = 1;
    strcpy_s(p->name, "Intel fixture");
    return 0;
}
int temp(Handle h, double *v) {
    if (h == &devices[1])
        return 0x40000006;
    *v = 43.5;
    return 0;
}
int freq(Handle, Frequency *v) {
    v->volts = -1;
    v->actual = 540;
    return 0;
}
struct Resolver {
    template <class T> T find(const string &name) const {
        if (name == "ctlInit")
            return reinterpret_cast<T>(initialize);
        if (name == "ctlClose")
            return reinterpret_cast<T>(finish);
        if (name == "ctlGetDeviceProperties")
            return reinterpret_cast<T>(properties);
        if (name == "ctlEnumerateDevices" || name == "ctlEnumTemperatureSensors" ||
            name == "ctlEnumFrequencyDomains")
            return reinterpret_cast<T>(enumerate);
        if (name == "ctlTemperatureGetState")
            return reinterpret_cast<T>(temp);
        if (name == "ctlFrequencyGetState")
            return reinterpret_cast<T>(freq);
        return nullptr; // Power domains absent.
    }
};
} // namespace
extern "C" int intel_fixture(void *context, Emit emit) noexcept {
    closed = false;
    Sink s{context, emit, {}, {}};
    try {
        readIntel(s, Resolver{});
    } catch (...) {
        return failed;
    }
    return closed ? ok : failed;
}
