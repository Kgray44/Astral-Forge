#include "read.hpp"
#include <initguid.h>
#include <devguid.h>
#include <devpkey.h>
#include <setupapi.h>
#include <wrl/client.h>
#include <dxgi1_4.h>
#include <dxcore.h>
#include <winternl.h>
#include <d3dkmthk.h>
using Microsoft::WRL::ComPtr;
using P = DXCoreAdapterProperty;
using S = DXCoreAdapterState;

static State status(HRESULT hr) {
    if (SUCCEEDED(hr))
        return ok;
    if (hr == E_ACCESSDENIED)
        return denied;
    if (hr == DXGI_ERROR_DEVICE_REMOVED)
        return gone;
    if (hr == E_NOTIMPL || hr == DXGI_ERROR_UNSUPPORTED || hr == E_NOINTERFACE)
        return unsupported;
    return failed;
}
static string utf8(const wchar_t *buf, int cap) {
    char text[512]{};
    int n = WideCharToMultiByte(CP_UTF8, 0, buf, int(wcsnlen_s(buf, cap)), text, sizeof(text), nullptr,
                                nullptr);
    return string(text, n);
}
static string version(u64 v) {
    return to_string(v >> 48) + "." + to_string((v >> 32) & 65535) + "." + to_string((v >> 16) & 65535) +
           "." + to_string(v & 65535);
}
static string xrtVersion() {
    wchar_t path[MAX_PATH]{};
    auto n = GetSystemDirectoryW(path, MAX_PATH);
    if (!n || n >= MAX_PATH)
        return {};
    std::wstring file = std::wstring(path) + L"\\xrt_coreutil.dll";
    DWORD bytes = GetFileVersionInfoSizeW(file.c_str(), nullptr);
    if (!bytes || bytes > 1024 * 1024)
        return {};
    std::vector<BYTE> buffer(bytes);
    VS_FIXEDFILEINFO *data = nullptr;
    UINT size = 0;
    if (!GetFileVersionInfoW(file.c_str(), 0, bytes, buffer.data()) ||
        !VerQueryValueW(buffer.data(), L"\\", reinterpret_cast<void **>(&data), &size) ||
        size < sizeof(*data))
        return {};
    return version((u64(data->dwFileVersionMS) << 32) | data->dwFileVersionLS);
}

// Passive lane: cached PnP properties only. Never open an adapter or a vendor runtime here.
static void passive(Sink &s) {
    for (auto cls : {&GUID_DEVCLASS_DISPLAY, &GUID_DEVCLASS_COMPUTEACCELERATOR}) {
        struct List {
            HDEVINFO h;
            ~List() {
                if (h != INVALID_HANDLE_VALUE)
                    SetupDiDestroyDeviceInfoList(h);
            }
        } list{SetupDiGetClassDevsW(cls, L"PCI", nullptr, DIGCF_PRESENT)};
        if (list.h == INVALID_HANDLE_VALUE)
            throw GetLastError() == ERROR_ACCESS_DENIED ? denied : failed;
        for (DWORD i = 0;; ++i) {
            SP_DEVINFO_DATA dev{sizeof(dev)};
            if (!SetupDiEnumDeviceInfo(list.h, i, &dev)) {
                if (GetLastError() != ERROR_NO_MORE_ITEMS)
                    throw failed;
                break;
            }
            if (i >= 64)
                throw exhausted;
            auto prop = [&](DWORD id, auto &v) {
                return SetupDiGetDeviceRegistryPropertyW(
                    list.h, &dev, id, nullptr, reinterpret_cast<BYTE *>(&v), sizeof(v), nullptr);
            };
            wchar_t name[256]{}, hw[2048]{}, driver[128]{};
            DWORD bus = 0, address = 0;
            unsigned vendor = 0;
            if (!prop(SPDRP_BUSNUMBER, bus) || !prop(SPDRP_ADDRESS, address) ||
                !prop(SPDRP_HARDWAREID, hw) || swscanf_s(hw, L"PCI\\VEN_%4x", &vendor) != 1)
                continue;
            bool compute = cls == &GUID_DEVCLASS_COMPUTEACCELERATOR;
            if (!prop(SPDRP_DEVICEDESC, name))
                wcscpy_s(name, L"PCI adapter");
            s.label = utf8(name, 256);
            bool npu = compute && s.label.find("NPU") != string::npos;
            s.key = (npu       ? "npu."
                     : compute ? "compute."
                               : "") +
                    pci(vendor, 0, bus, address >> 16, address & 65535);
            CM_POWER_DATA power{};
            State q = prop(SPDRP_DEVICE_POWER_DATA, power)    ? ok
                      : GetLastError() == ERROR_ACCESS_DENIED ? denied
                                                              : unavailable;
            auto d = power.PD_MostRecentPowerState;
            if (q == ok && (d < PowerDeviceD0 || d > PowerDeviceD3))
                q = unavailable;
            s.info("SPDRP_DEVICE_POWER_DATA.PD_MostRecentPowerState", q, "D" + to_string(int(d) - 1),
                   "Most recent OS device power state. D0 does not imply activity or D3 rail-off.");
            DEVPROPTYPE type{};
            BOOL present =
                SetupDiGetDevicePropertyW(list.h, &dev, &DEVPKEY_Device_DriverVersion, &type,
                                          reinterpret_cast<BYTE *>(driver), sizeof(driver), nullptr, 0);
            s.info("DEVPKEY_Device_DriverVersion", present ? ok : unavailable, utf8(driver, 128),
                   "Installed PnP driver version");
            if (npu && (vendor == 0x1022 || vendor == 0x1002)) {
                auto v = xrtVersion();
                s.info("GetFileVersionInfoW.xrt_coreutil", v.empty() ? unavailable : ok, v,
                       "System32 AMD XRT file version only. Runtime activation unknown.");
            }
        }
    }
}

static void kernel(Sink &s, LUID id) {
    D3DKMT_OPENADAPTERFROMLUID open{};
    open.AdapterLuid = id;
    NTSTATUS r = D3DKMTOpenAdapterFromLuid(&open);
    struct Close {
        D3DKMT_CLOSEADAPTER v;
        ~Close() {
            if (v.hAdapter)
                (void)D3DKMTCloseAdapter(&v);
        }
    } close{{open.hAdapter}};
    auto query = [&](KMTQUERYADAPTERINFOTYPE type, auto &data) {
        D3DKMT_QUERYADAPTERINFO info{open.hAdapter, type, &data, sizeof(data)};
        NTSTATUS rc = r < 0 ? r : D3DKMTQueryAdapterInfo(&info);
        if (rc >= 0)
            return ok;
        if (ULONG(rc) == 0xc0000022)
            return denied;
        if (ULONG(rc) == 0xc00000bb || ULONG(rc) == 0xc000000d)
            return unsupported;
        return failed;
    };
    D3DKMT_ADAPTERADDRESS addr{};
    auto q = query(KMTQAITYPE_ADAPTERADDRESS, addr);
    s.info("KMTQAITYPE_ADAPTERADDRESS", q,
           to_string(addr.BusNumber) + "." + to_string(addr.DeviceNumber) + "." +
               to_string(addr.FunctionNumber),
           "PCI bus.device.function");
    D3DKMT_ADAPTERTYPE t{};
    q = query(KMTQAITYPE_ADAPTERTYPE, t);
    s.put("KMTQAITYPE_ADAPTERTYPE.RenderSupported", "bool", q, t.RenderSupported, "Render capability");
    s.put("KMTQAITYPE_ADAPTERTYPE.DisplaySupported", "bool", q, t.DisplaySupported,
          "Display capability");
    D3DKMT_WDDM_2_7_CAPS caps{};
    q = query(KMTQAITYPE_WDDM_2_7_CAPS, caps);
    s.put("KMTQAITYPE_WDDM_2_7_CAPS.HwSchEnabled", "bool", q, caps.HwSchEnabled,
          "Hardware scheduling enabled");
    s.put("KMTQAITYPE_WDDM_2_7_CAPS.HwSchSupported", "bool", q, caps.HwSchSupported,
          "Hardware scheduling capability");
    D3DKMT_CROSSADAPTERRESOURCE_SUPPORT tier{};
    q = query(KMTQAITYPE_CROSSADAPTERRESOURCE_SUPPORT, tier);
    s.info("KMTQAITYPE_CROSSADAPTERRESOURCE_SUPPORT", q, to_string(tier.SupportTier),
           "Resource sharing tier. No traffic inference.");
    D3DKMT_ADAPTER_PERFDATA perf{};
    q = query(KMTQAITYPE_ADAPTERPERFDATA, perf);
    s.put("KMTQAITYPE_ADAPTERPERFDATA.Temperature", "deciC",
          q == ok && !perf.Temperature ? unavailable : q, perf.Temperature,
          "Physical node 0 adapter temperature, zero ambiguous");
    s.put("KMTQAITYPE_ADAPTERPERFDATA.MemoryFrequency", "Hz",
          q == ok && !perf.MemoryFrequency ? unavailable : q, double(perf.MemoryFrequency),
          "Physical node 0 memory clock");
}

struct Paths {
    UINT32 count = 0;
    DISPLAYCONFIG_PATH_INFO paths[64]{};
    State state = unavailable;
    Paths() {
        DISPLAYCONFIG_MODE_INFO modes[192]{};
        count = 64;
        UINT32 m = 192;
        auto result = QueryDisplayConfig(QDC_ONLY_ACTIVE_PATHS, &count, paths, &m, modes, nullptr);
        state = result == ERROR_SUCCESS ? ok : result == ERROR_ACCESS_DENIED ? denied : failed;
        if (state != ok)
            count = 0;
    }
    void report(Sink &s, LUID id) const {
        u32 active = 0;
        for (u32 j = 0; j < count; j++) {
            auto &path = paths[j];
            if (luid(path.targetInfo.adapterId) != luid(id))
                continue;
            ++active;
            auto prefix = "QueryDisplayConfig.target[" + to_string(path.targetInfo.id) + "].";
            s.info(prefix + "outputTechnology", ok, to_string(u32(path.targetInfo.outputTechnology)),
                   "Active DISPLAYCONFIG_VIDEO_OUTPUT_TECHNOLOGY code");
            s.info(prefix + "source", ok,
                   luid(path.sourceInfo.adapterId) + "." + to_string(path.sourceInfo.id),
                   "Active VidPN source LUID and ID for this target");
        }
        s.put("QueryDisplayConfig.activeTargets", "targets", state, active,
              "Active target paths driven by this adapter");
    }
};

static void graphics(Sink &s) {
    ComPtr<IDXGIFactory1> factory;
    auto hr = CreateDXGIFactory1(IID_PPV_ARGS(&factory));
    if (FAILED(hr))
        throw status(hr);
    Paths paths;
    for (u32 i = 0;; ++i) {
        s.check();
        ComPtr<IDXGIAdapter1> adapter;
        hr = factory->EnumAdapters1(i, &adapter);
        if (hr == DXGI_ERROR_NOT_FOUND)
            break;
        if (FAILED(hr))
            throw status(hr);
        if (i >= 64)
            throw exhausted;
        DXGI_ADAPTER_DESC1 desc{};
        if (FAILED(adapter->GetDesc1(&desc)) || (desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE))
            continue;
        s.key = luid(desc.AdapterLuid);
        s.label = utf8(desc.Description, 128);
        s.put("DXGI_ADAPTER_DESC1.VendorId", "id", ok, desc.VendorId, "PCI vendor");
        s.put("DXGI_ADAPTER_DESC1.DeviceId", "id", ok, desc.DeviceId, "PCI device model");
        s.put("DXGI_ADAPTER_DESC1.DedicatedVideoMemory", "B", ok, double(desc.DedicatedVideoMemory),
              "Dedicated video capacity");
        s.put("DXGI_ADAPTER_DESC1.DedicatedSystemMemory", "B", ok, double(desc.DedicatedSystemMemory),
              "Dedicated system capacity");
        s.put("DXGI_ADAPTER_DESC1.SharedSystemMemory", "B", ok, double(desc.SharedSystemMemory),
              "Maximum shared system memory");
        ComPtr<IDXGIAdapter3> a3;
        auto base = adapter.As(&a3);
        for (auto group : {DXGI_MEMORY_SEGMENT_GROUP_LOCAL, DXGI_MEMORY_SEGMENT_GROUP_NON_LOCAL}) {
            DXGI_QUERY_VIDEO_MEMORY_INFO mem{};
            auto q = status(FAILED(base) ? base : a3->QueryVideoMemoryInfo(0, group, &mem));
            string key = group == DXGI_MEMORY_SEGMENT_GROUP_LOCAL ? "QueryVideoMemoryInfo.local."
                                                                  : "QueryVideoMemoryInfo.nonlocal.";
            s.put(key + "Budget", "B", q, double(mem.Budget), "Calling worker budget, node 0");
            s.put(key + "CurrentUsage", "B", q, double(mem.CurrentUsage),
                  "Calling worker usage, node 0");
            s.put(key + "CurrentReservation", "B", q, double(mem.CurrentReservation),
                  "Calling worker reservation, node 0");
        }
        paths.report(s, desc.AdapterLuid);
        kernel(s, desc.AdapterLuid);
    }
}
static void activity(Sink &s, IDXCoreAdapter *a, bool clients) {
    auto query = [&](S state, const auto &input, auto &output) {
        return a->IsQueryStateSupported(state) ? status(a->QueryState(state, &input, &output))
                                               : unsupported;
    };
    ComPtr<IDXCoreAdapter1> v1;
    a->QueryInterface(IID_PPV_ARGS(&v1));
    u32 nodes = 0;
    auto nq = status(a->GetProperty(P::PhysicalAdapterCount, &nodes));
    s.put("DXCore.PhysicalAdapterCount", "nodes", nq, nodes, "Linked physical adapter count");
    if (nq != ok)
        nodes = 1; // Query node 0 only when the count property is absent.
    if (nodes > 16)
        throw exhausted;
    u32 pids[256]{};
    DXCoreAdapterProcessSetQueryInput set{256, pids};
    DXCoreAdapterProcessSetQueryOutput result{};
    auto before = now();
    auto pq = clients ? query(S::AdapterInUseProcessSet, set, result) : unsupported;
    if (clients)
        s.put("DXCore.AdapterInUseProcessSet.processesTotal", "processes", pq, result.processesTotal,
              "OS candidate process set size. Presence does not imply work on this adapter.");
    if (result.processesWritten > 256 || result.processesTotal > 256)
        throw exhausted;
    u32 skipped = 0;
    for (u32 node = 0; node < nodes; ++node) {
        string prefix = "DXCore.node[" + to_string(node) + "].";
        u32 engines = 0;
        State eq =
            v1 ? status(v1->GetPropertyWithInput(P::AdapterEngineCount, &node, &engines)) : unsupported;
        s.put(prefix + "AdapterEngineCount", "engines", eq, engines, "Engine count on physical adapter");
        if (engines > 128)
            throw exhausted;
        if (!clients)
            for (u32 i = 0; i < engines; ++i) {
                DXCoreAdapterEngineIndex index{node, i};
                DXCoreEngineQueryInput input{index, 0};
                DXCoreEngineQueryOutput output{};
                auto q = query(S::AdapterEngineRunningTimeMicroseconds, input, output);
                string engine = prefix + "engine[" + to_string(i) + "].";
                wchar_t name[128]{};
                DXCoreEngineNamePropertyInput in{index, 128, name};
                DXCoreEngineNamePropertyOutput out{};
                auto label = SUCCEEDED(v1->GetPropertyWithInput(P::AdapterEngineName, &in, &out))
                                 ? utf8(name, 128)
                                 : string{};
                s.count(engine + "AdapterEngineRunningTimeMicroseconds", "us", q, output.runningTime,
                        "Cumulative engine running time " + label);
                DXCoreFrequencyQueryOutput freq{};
                q = query(S::AdapterEngineFrequencyHertz, index, freq);
                s.put(engine + "AdapterEngineFrequencyHertz", "Hz",
                      q == ok && !freq.frequency ? unavailable : q, double(freq.frequency),
                      "Engine clock " + label);
            }
        if (!clients)
            for (auto type : {DXCoreMemoryType::Dedicated, DXCoreMemoryType::Shared}) {
                DXCoreMemoryQueryInput in{node, type};
                DXCoreMemoryUsage mem{};
                auto q = query(S::AdapterMemoryUsageBytes, in, mem);
                string scope = prefix + (type == DXCoreMemoryType::Dedicated ? "dedicated." : "shared.");
                s.put(scope + "AdapterMemoryUsageBytes.committed", "B", q, double(mem.committed),
                      "Adapter commitment");
                s.put(scope + "AdapterMemoryUsageBytes.resident", "B", q, double(mem.resident),
                      "Adapter residency");
            }
        for (u32 j = 0; pq == ok && j < result.processesWritten; ++j) {
            s.check();
            u32 pid = pids[j];
            Process process(pid, before);
            if (!process.birth) {
                ++skipped;
                continue;
            }
            for (u32 i = 0; i < engines; ++i) {
                DXCoreEngineQueryInput in{{node, i}, pid};
                DXCoreEngineQueryOutput out{};
                auto q = query(S::AdapterEngineRunningTimeByProcessMicroseconds, in, out);
                if (q == ok && !out.processQuerySucceeded)
                    q = unavailable;
                if (q == ok && !out.runningTime)
                    continue; // Sparse process series
                s.count(prefix + "engine[" + to_string(i) +
                            "].AdapterEngineRunningTimeByProcessMicroseconds",
                        "us", q, out.runningTime, "Per-process cumulative engine time", pid,
                        process.birth);
            }
            for (auto type : {DXCoreMemoryType::Dedicated, DXCoreMemoryType::Shared}) {
                DXCoreProcessMemoryQueryInput in{node, type, pid};
                DXCoreProcessMemoryQueryOutput out{};
                auto q = query(S::AdapterMemoryUsageByProcessBytes, in, out);
                if (q == ok && !out.processQuerySucceeded)
                    q = unavailable;
                string scope = prefix + (type == DXCoreMemoryType::Dedicated ? "dedicated." : "shared.");
                s.put(scope + "AdapterMemoryUsageByProcessBytes.resident", "B", q,
                      double(out.memoryUsage.resident), "Process residency. Shared pages may overlap.",
                      {}, pid, process.birth);
            }
        }
    }
    if (clients)
        s.put("DXCore.AdapterInUseProcessSet.unresolved", "entries", pq, skipped,
              "Node and PID pairs without verified creation time");
}
static void compute(Sink &s, bool clients) {
    Library dll(L"dxcore.dll");
    auto create = dll.find<HRESULT(WINAPI *)(REFIID, void **)>("DXCoreCreateAdapterFactory");
    if (!create)
        throw unsupported;
    ComPtr<IDXCoreAdapterFactory> factory;
    auto hr = create(IID_PPV_ARGS(&factory));
    if (FAILED(hr))
        throw status(hr);
    std::set<string> seen;
    for (auto attr :
         {DXCORE_HARDWARE_TYPE_ATTRIBUTE_NPU, DXCORE_HARDWARE_TYPE_ATTRIBUTE_COMPUTE_ACCELERATOR,
          DXCORE_ADAPTER_ATTRIBUTE_D3D12_CORE_COMPUTE, DXCORE_ADAPTER_ATTRIBUTE_D3D12_GRAPHICS}) {
        ComPtr<IDXCoreAdapterList> list;
        if (FAILED(factory->CreateAdapterList(1, &attr, IID_PPV_ARGS(&list))))
            continue;
        if (list->GetAdapterCount() > 64)
            throw exhausted;
        for (u32 j = 0; j < list->GetAdapterCount(); ++j) {
            ComPtr<IDXCoreAdapter> a;
            if (FAILED(list->GetAdapter(j, IID_PPV_ARGS(&a))))
                continue;
            bool hw = false;
            LUID id{};
            if (FAILED(a->GetProperty(P::IsHardware, &hw)) || !hw ||
                FAILED(a->GetProperty(P::InstanceLuid, &id)))
                continue;
            if (!seen.insert(luid(id)).second)
                continue;
            bool npu = a->IsAttributeSupported(DXCORE_HARDWARE_TYPE_ATTRIBUTE_NPU);
            bool gpu = a->IsAttributeSupported(DXCORE_HARDWARE_TYPE_ATTRIBUTE_GPU) ||
                       a->IsAttributeSupported(DXCORE_ADAPTER_ATTRIBUTE_D3D12_GRAPHICS);
            s.key = (npu ? "npu." : gpu ? "" : "compute.") + luid(id);
            char name[512]{};
            size_t size = 0;
            if (SUCCEEDED(a->GetPropertySize(P::DriverDescription, &size)) && size &&
                size < sizeof(name) && SUCCEEDED(a->GetProperty(P::DriverDescription, size, name)))
                s.label = name;
            else
                s.label = "DXCore adapter";
            bool integrated = false;
            auto q = status(a->GetProperty(P::IsIntegrated, &integrated));
            s.put("DXCore.IsIntegrated", "bool", q, integrated, "Integrated adapter reported by driver");
            u64 driver = 0;
            q = status(a->GetProperty(P::DriverVersion, &driver));
            s.info("DXCore.DriverVersion", q == ok && !driver ? unavailable : q, version(driver),
                   "Driver version as four words");
            s.put("DXCore.D3D12_GENERIC_ML", "bool", ok,
                  a->IsAttributeSupported(DXCORE_ADAPTER_ATTRIBUTE_D3D12_GENERIC_ML),
                  "Generic machine learning support only");
            activity(s, a.Get(), clients);
        }
    }
}

extern "C" int read_graphics(int provider, void *context, Emit emit) noexcept {
    Sink s{context, emit, {}, {}};
    try {
        switch (provider) {
        case 0:
            passive(s);
            break;
        case 1:
            graphics(s);
            break;
        case 2:
            compute(s, false);
            break;
        case 3:
            nvml(s);
            break;
        case 4:
            nvapi(s);
            break;
        case 5:
            adl(s);
            break;
        case 6:
            intel(s);
            break;
        case 7:
            compute(s, true);
            break;
        default:
            return unsupported;
        }
        return ok;
    } catch (State q) {
        return q;
    } catch (...) {
        return failed;
    }
}
