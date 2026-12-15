import test from "node:test";
import assert from "node:assert/strict";
import { keyOf } from "./explorer/model.ts";
import { graphicsView } from "./graphics.ts";

const summary = "graphics.engines.summary", power = "graphics.pnp",
  raw = "graphics.engines", dxgi = "graphics.dxgi";
function fixture() {
  const stream = {
    run: "run-1",
    providers: [summary, power, raw, dxgi].map(provider =>
      ({provider, status: "Active", health: {state: "Available"}})),
  };
  const book = {
    live: true, status: "Live", snapshot: {observation: {profile: "Graphics"}},
    channels: new Map(),
  };
  function add(provider, device, suffix, number, unit, kind = "Gauge") {
    const id = device + "/" + suffix;
    const row = {
      key:keyOf(provider,id), provider, id, unit, device, kind, domain:"Gpu", label:"Board " + device,
      source: provider === summary ? "dxcore" : provider.split(".")[1],
      origin: "Derived", canonical: JSON.stringify(["Gpu","Boot","first",device]),
      state: "Available", stale: provider === power ? 15e6 : provider === dxgi ? 90e6 : 3e6,
      received: 0, age: 0,
      latest: {seq: 4, mono: 91e6, run: stream.run, gap: provider === dxgi,
        quality: "Good", number, exact: provider === power ? "D0" : String(number)},
    };
    book.channels.set(keyOf(provider,id),row);
    return row;
  }
  function board(device, integrated, value) {
    const adapter = add(power, "pci."+device, "SPDRP_DEVICE_POWER_DATA.PD_MostRecentPowerState", null, "enum", "Enumeration");
    add(summary,device,"vendor_id",4318,"id");
    add(summary,device,"device_id",123,"id");
    add(summary,device,"integrated",integrated,"bool","Boolean");
    const complete = add(summary,device,"complete",1,"bool","Boolean");
    const load = add(summary,device,"busiest_engine_pct",value,"%");
    return {adapter,complete,load};
  }
  const discrete = board("luid.17",0,34);
  const integrated = board("luid.81",1,0);
  const view = (now = 0) => graphicsView(book,stream,now);
  return {view,book,stream,add,board,discrete,integrated};
}

test("Windows power state is never treated as activity and recordings stay separate", () => {
  const {book,view,discrete} = fixture();
  book.snapshot.observation.profile = "Standard";
  assert.equal(view().boards.length,2);
  assert.deepEqual(view().gauges,{});
  discrete.adapter.latest.exact = "D3";
  assert.equal(view().boards[0].state,"D3");
  assert.equal(view(15000).boards.length,0);
  book.live = false;
  assert.equal(view().boards.length,0);
});
test("Separate adapters, zero, partial coverage and ambiguous binding", () => {
  const {discrete,view,board} = fixture();
  discrete.complete.latest.number = 0;
  assert.match(view().gauges.gpu.name,/partial/);
  assert.equal(view().gauges.gpu.value,34);
  assert.equal(view().gauges.igpu.value,0);
  board("luid.24",0,71);
  assert.equal(view().gauges.gpu,undefined);
  assert.equal(view().gauges.igpu.value,0);
});
test("A UI refresh never renews a stale reading or stitches over gaps", () => {
  const {discrete,view,stream,integrated} = fixture();
  discrete.load.age = 200000;
  assert.equal(view(2799).gauges.gpu.value,34);
  assert.equal(view(2800).gauges.gpu,undefined);
  discrete.load.latest.gap = true;
  assert.equal(view().gauges.gpu,undefined);
  discrete.load.latest.gap = false;
  discrete.complete.latest.seq--;
  assert.equal(view().gauges.gpu,undefined);
  discrete.complete.latest.seq++;
  integrated.adapter.latest.exact = "D3";
  assert.deepEqual(view().gauges,{});
  integrated.adapter.latest.exact = "D0";
  integrated.adapter.age = 4000000;
  assert.deepEqual(view().gauges,{});
  integrated.adapter.age = 0;
  stream.providers[0].status = "Stale";
  assert.deepEqual(view().gauges,{});
  stream.providers[0].status = "Active";
  stream.run = "run-2";
  assert.deepEqual(view().gauges,{});
});
test("DXCore adapter residency, isolated KMT temperature and expiry", () => {
  const {view,add} = fixture(), device = "luid.17";
  add(raw,device,"DXCore.node[0].dedicated.AdapterMemoryUsageBytes.resident",2**30,"B");
  add(dxgi,device,"QueryVideoMemoryInfo.local.CurrentUsage",42,"B");
  add(dxgi,device,"DXGI_ADAPTER_DESC1.VendorId",4318,"id");
  const model = add(dxgi,device,"DXGI_ADAPTER_DESC1.DeviceId",123,"id");
  const temp = add(dxgi,device,"KMTQAITYPE_ADAPTERPERFDATA.Temperature",572,"deciC");
  assert.equal(view().gauges.vram.value,1024);
  assert.equal(view().gauges.temp.value,57.2);
  const counter = add(summary,device,"busiest_engine_pct",null,"%");
  counter.latest.quality = "Missing";
  assert.equal(view().gauges.gpu,undefined);
  assert.equal(view().gauges.temp.value,57.2);
  temp.age = 90e6;
  assert.equal(view().gauges.temp,undefined);
  temp.age = 0;
  temp.latest.number = 0;
  assert.equal(view().gauges.temp,undefined);
  temp.latest.number = 572;
  model.latest.number++;
  assert.equal(view().gauges.temp,undefined);
  model.latest.number--;
  temp.canonical = "different boot";
  assert.equal(view().gauges.temp,undefined);
});
test("NVML driver watts require one fresh, byte-matched PCI identity, never an engine percentage", () => {
  const provider="graphics.nvml-power", device="pci.4318.0.11.0.0";
  const {book,add,stream,view} = fixture();
  const state=add("graphics.pnp",device,"SPDRP_DEVICE_POWER_DATA.PD_MostRecentPowerState",null,"enum","Enumeration");
  stream.providers.push({provider,status:"Active",health:{state:"Available"}});
  function supply(id,value,unit) {
    const numeric=typeof value === "number";
    const s=add(provider,device,id,numeric ? value : null,unit,numeric?"Gauge":"Enumeration");
    s.latest.gap=true;
    s.latest.exact=String(value);
    s.stale=15e6;
    s.origin="DriverReport";
    s.raw={descriptor:{original_id:id}};
    return s;
  }
  const report=supply("nvmlDeviceGetPowerUsage",12345,"mW");
  const address=supply("nvmlDeviceGetPciInfo_v3.busId","00000000:0B:00.0","enum");
  const identity=supply("nvmlDeviceGetPciInfo_v3.pciDeviceId",0x123410de,"id");
  supply("nvmlSystemGetDriverVersion","fixture","enum");
  const utc=supply("power.observed_utc_us",1777000000000000,"us");
  assert.equal(view().power.watts,12.345);
  assert.equal(view().power.key, keyOf(provider,report.id));
  assert.equal(view().boards.length,3);
  assert.equal(view().gauges.temp,undefined);
  assert.equal(view().archive.gpuWatts.divisor,1000);
  const temp=supply("nvmlDeviceGetTemperature[0]",61,"C");
  const acquired=supply("temperature.observed_utc_us",utc.latest.number+20,"us");
  acquired.origin="OperatingSystem";
  assert.equal(view().gauges.temp.value,61);
  assert.equal(view().archive.temp.series.key,temp.key);
  for (const [obj,key,bad] of [
    [temp.latest,"number",0],[temp.latest,"number",151],[temp.latest,"number",null],
    [temp.latest,"quality","Unsupported"],[temp.latest,"quality","Denied"],
    [temp,"unit","deciC"],[temp,"canonical","another device"],[temp,"age",15e6],
    [acquired.latest,"number",utc.latest.number-1],[acquired.latest,"seq",10],
    [acquired,"origin","DriverReport"],[acquired.latest,"quality","Invalid"],
  ]) {
    const old=obj[key];
    obj[key]=bad;
    assert.equal(view().gauges.temp,undefined,key);
    assert.equal(view().power.watts,12.345);
    obj[key]=old;
  }
  stream.providers[0].status="Stale";
  assert.equal(view().gauges.temp.value,61);
  assert.equal(view().gauges.temp.device,device);
  assert.equal(view().power.watts,12.345);
  report.age=14e6;
  assert.equal(view(999).power.watts,12.345);
  assert.equal(view(1000).power, undefined);
  report.age=0;
  for(const [obj,key,bad] of [
    [report.latest,"quality","Denied"],[report.latest,"number",null],
    [report.latest,"number",NaN],[report.latest,"number",-1],
    [report,"unit","W"],[report,"canonical","another boot"],
    [utc.latest,"seq",22],[address.latest,"exact","00000000:0C:00.0"],
    [identity.latest,"number",0x12341002],[state.latest,"exact","D3"],
    [book.snapshot,"paused",true],[book.snapshot.observation,"profile","Standard"],
    [stream.providers.at(-1),"status","Conflict"],
  ]){
    const original=obj[key];
    obj[key]=bad;
    assert.equal(view().power, undefined,key);
    assert.equal(view().gauges.temp,undefined,key);
    obj[key]=original;
  }
  report.latest.number=0;
  assert.equal(view().power,undefined);
  report.latest.number=0xffffffff;
  assert.equal(view().power,undefined);
});
