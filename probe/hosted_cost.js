// Hosted smoke only. Measure a real WebView with no DevTools port or page driver.
window.addEventListener("DOMContentLoaded", async () => {
  const show = stage => { document.title="AF test "+stage; };
  const find = selector=>document.querySelector(selector);
  const sleep=ms=>new Promise(r=>setTimeout(r,ms));
  const wait=async test=>{
    const deadline=performance.now()+22000;
    while (!test()){
      if(performance.now()>deadline)throw Error("stage timeout");
      await sleep(100);
    }
  };
  try {
    await wait(()=>find('[aria-label="Skip First Ignition"]')||find(".native"));
    find('[aria-label="Skip First Ignition"]')?.click();
    await wait(()=>find(".native .status .on"));
    await sleep(4000);
    const modes=["spatial","flat","minimized"];
    let arm=0;
    for(let shift=0;shift<3;shift++){
      for (const mode of [...modes.slice(shift),...modes.slice(0,shift)]){
        const label=mode==="flat"?"Flat":"Spatial";
        const render=mode==="flat"?"suspended":"spatial";
        const ready=()=>find('.native[data-visible="true"][data-render="'+render+'"] .status .on') &&
          find('button[aria-label="'+label+'"][aria-pressed=true]');
        const name=++arm+" "+mode;
        await wait(()=>find('.native[data-visible="true"] .status .on'));
        find('button[aria-label="'+label+'"]').click();
        await wait(ready);
        if(mode==="minimized"){
          show(name);
          await wait(()=>find('.native[data-visible="false"][data-render="suspended"]')&&!find("canvas"));
          await wait(()=>find('.native[data-visible="true"]'));
          continue;
        }
        show(name);
        const times=[],begin=performance.now();
        await new Promise((resolve,reject)=>{
          function tick(t){
            if(document.hidden||!ready())return reject(Error("lost view"));
            if(t-begin>9000)return resolve();
            if(t-begin>=1000 && t-begin<7000 && times.length<4000)times.push(t);
            requestAnimationFrame(tick);
          }
          requestAnimationFrame(tick);
        });
        const delta=times.slice(1).map((t,i)=>t-times[i]).sort((a,b)=>a-b);
        const rate=delta.length?1000*delta.length/(times.at(-1)-times[0]):0;
        show("timing "+arm+" "+rate.toFixed(1)+" "+(delta[Math.ceil(.95*delta.length)-1]??0).toFixed(1));
        await sleep(650);
      }
    }
    const {saved,dropped,faults}=await window.__TAURI_INTERNALS__.invoke("snapshot");
    show("counts "+saved+" "+dropped+" "+faults);
  } catch(e) { show("failed "+e.message.slice(0,28)); }
});
