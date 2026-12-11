const sceneEditor=(()=>{
  let slot=0,selected="",busy=false,timingEdited=false;
  const timing=el("scene-timing"),bars=el("scene-bars"),scope=el("scene-scope"),destination=el("scene-destination");
  const msg=text=>{el("scene-message").textContent=text;};
  function options(select,items){
    select.replaceChildren(...items.map(([value,label])=>{const o=node("option",label);o.value=value;return o;}));
  }
  function barVisibility(){el("scene-bars-label").hidden=!["Bars","Fade"].includes(timing.value);}
  timing.onchange=()=>{timingEdited=true;barVisibility();};bars.oninput=()=>{timingEdited=true;};
  function show(s){
    if(el("scene-editor").hidden)return;
    const id=JSON.stringify([s.project,slot]), current=s.scenes[slot];
    if(id!==selected){
      selected=id;scope.value=current.scope??"All";
      options(destination,s.scenes.flatMap((_,i)=>i===slot?[]:[[i+1,"Slot "+(i+1)]]));
      msg("");
    }
    if(!timingEdited){timing.value=s.scene_timing;bars.value=s.scene_bars;}
    barVisibility();
    s.scenes.forEach((scene,i)=>{
      const b=el("scene-slots").children[i];b.textContent=(i+1)+" · "+scene.state;
      b.setAttribute("aria-pressed",String(i===slot));b.disabled=busy;
    });
    el("scene-status").textContent=s.scene_status+(s.scene_progress==null?"":" · "+s.scene_progress+"%");
    el("scene-capture").textContent=current.scope?"Replace capture":"Capture";
    el("scene-capture").disabled=busy;el("scene-copy").disabled=el("scene-recall").disabled=busy || !current.scope;
  }
  async function submit(action){
    if(busy || !lastView)return;
    const s=lastView,current=s.scenes[slot],body={project:s.project,slot:slot+1,version:current.version,action};
    if(action==="capture"){
      body.scope=scope.value;
      if(current.scope && !confirm("Replace the capture in slot "+body.slot+"?"))return;
    }else if(action==="copy"){
      body.destination=Number(destination.value);const to=s.scenes[body.destination-1];
      body.destination_version=to.version;
      if(to.scope && !confirm("Replace the capture in slot "+body.destination+"?"))return;
    }else{
      if(!bars.reportValidity())return;
      body.timing=timing.value;body.bars=Number(bars.value);
    }
    busy=true;++pending;const seq=++generation;show(s);
    try{
      const result=await api("/api/channel/"+channel+"/scene",{method:"POST",headers:{"Content-Type":"application/json"},body:JSON.stringify(body)});
      if(seq===generation){if(action==="recall")timingEdited=false;windowRender(result);msg({copy:"Copied.",capture:"Captured.",recall:"Recall accepted."}[action]);}
    }catch(e){msg(e.message+" · Check the current slots before retrying.");}
    finally{busy=false;--pending;if(lastView)show(lastView);}
  }
  for(const action of ["capture","copy","recall"])el("scene-"+action).onclick=()=>submit(action);
  for(let i=0;i<4;++i){
    const b=node("button");b.onclick=()=>{slot=i;if(lastView)show(lastView);};el("scene-slots").append(b);
  }
  return {show,load:async()=>{
    const data=await api("/api/scene-options");options(scope,data.scopes);options(timing,data.timings);bars.max=data.max_bars;
  }};
})();
