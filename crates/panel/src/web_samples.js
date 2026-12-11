const sampleLibrary=(()=>{
  const select=el("sample-slot"),audio=el("sample-preview"),file=el("sample-file"),message=el("sample-message");
  let slots=[],readAt=0,loading=false,uploading=false;
  async function refresh(force=false){
    if(loading || (!force && Date.now()-readAt<2000))return;
    loading=true;
    try{
      const data=await api("/api/samples");
      if(JSON.stringify(data)!==JSON.stringify(slots)){
        const previous=select.value;slots=data;
        select.replaceChildren(...slots.map(s=>{
          const o=node("option",s.label+(s.factory?" · Factory":s.occupied?" · Imported":" · Empty"));o.value=s.number;return o;
        }));
        if(previous)select.value=previous;
      }
      readAt=Date.now();
    }finally{loading=false;}
  }
  function show(s){
    if(el("sample-library").hidden){if(!audio.paused)audio.pause();return;}
    const slot=slots[select.selectedIndex];if(!slot)return;
    const current=s.values[catalog.findIndex(p=>p.id==="instrument.sample_slot")];
    el("sample-assignment").textContent=s.channels[channel-1]+" · "+(current?(slots[current-1]?.label??"Slot "+current):"Plaits");
    el("sample-playback").hidden=!slot.occupied;el("sample-upload").hidden=slot.occupied;
    const url="/api/samples/"+slot.number;
    if(slot.occupied){
      if(audio.getAttribute("src")!==url)audio.src=url;
      const link=el("sample-download");link.href=url;link.download=slot.label+".wav";
    }else if(audio.hasAttribute("src")){audio.removeAttribute("src");audio.load();}
    el("sample-assign").disabled=current===slot.number;
    select.disabled=uploading;el("sample-upload").querySelector("button").disabled=uploading;
  }
  select.onchange=()=>{message.textContent="";if(lastView)show(lastView);};
  el("sample-assign").onclick=()=>{if(lastView)send("parameter",{parameter:"instrument.sample_slot",value:Number(select.value)});};
  el("sample-upload").onsubmit=async event=>{
    event.preventDefault();if(uploading || !file.files.length)return;
    const slot=Number(select.value);uploading=true;show(lastView);message.textContent="Importing…";
    try{
      const r=await fetch("/api/samples/"+slot+"/import/"+el("sample-normalize").checked,{method:"POST",headers:{"Content-Type":"audio/wav"},body:file.files[0]});
      if(!r.ok)throw Error(await r.text());
      const frames=await r.json();message.textContent="Imported "+frames.toLocaleString()+" stereo frames.";file.value="";
    }catch(e){message.textContent=e.message;}
    finally{uploading=false;readAt=0;await refresh(true).catch(()=>{});if(lastView)show(lastView);}
  };
  return {show,refresh};
})();
