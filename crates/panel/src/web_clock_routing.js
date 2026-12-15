const clockEditor=(()=>{
  const mode=el("clock-mode"),port=el("clock-port"),resolution=el("clock-resolution"),message=el("clock-message");
  let project,previous,dirty=false,busy=false;
  async function load(){
    const ppqn=await api("/api/clock-resolutions");
    gpioOutputs.setup(ppqn);
    for(const [field,items] of [[port,[1,2,3,4,5,6,7,8]],[resolution,ppqn]]){
      field.replaceChildren(...items.map(value=>{const o=node("option",value);o.value=value;return o;}));
    }
  }
  function description(s){
    const host=s.audio?.clock_output.route,r=s.clock_route;
    if(!host || r.mode==="off")return "Off";
    return host[0]+" · port "+(r.port??host[1])+" · "+(r.ppqn??host[2])+" PPQN";
  }
  function reset(s){
    previous=s.clock_route;project=s.project;mode.value=previous.mode;
    const host=s.audio?.clock_output.route;
    port.value=previous.port??host?.[1]??1;resolution.value=previous.ppqn??host?.[2]??24;
    dirty=false;message.textContent="";
  }
  function show(s){
    if(el("clock-editor").hidden)return;
    if(project!==s.project || (!dirty && JSON.stringify(previous)!==JSON.stringify(s.clock_route)))reset(s);
    if(mode.value==="adapter"){
      const host=s.audio?.clock_output.route;port.value=host?.[1]??1;resolution.value=host?.[2]??24;
    }
    const showValues=mode.value==="project" || (mode.value==="adapter" && Boolean(s.audio?.clock_output.route));
    port.parentElement.hidden=resolution.parentElement.hidden=!showValues;
    const stale=dirty && JSON.stringify(previous)!==JSON.stringify(s.clock_route);
    mode.disabled=busy;port.disabled=resolution.disabled=busy || mode.value!=="project";
    el("clock-apply").disabled=busy || !dirty || stale;el("clock-reload").disabled=busy;
    const host=s.audio?.clock_output.route;
    el("clock-destination").textContent=host?"Adapter destination · "+host[0]:"Adapter offline · Clock settings can still be saved";
    if(stale)message.textContent="Clock routing changed. Reload before applying edits.";
  }
  for(const field of [mode,port,resolution])field.onchange=()=>{dirty=true;message.textContent="Staged changes";show(lastView);};
  el("clock-reload").onclick=()=>{if(lastView){reset(lastView);show(lastView);message.textContent="Reloaded.";}};
  el("clock-form").onsubmit=async e=>{
    e.preventDefault();if(busy || !lastView)return;
    const route={mode:mode.value};if(route.mode==="project"){route.port=Number(port.value);route.ppqn=Number(resolution.value);}
    const seq=++generation;busy=true;++pending;show(lastView);
    try{
      const s=await api("/api/channel/"+channel+"/clock-route",{method:"POST",headers:{"Content-Type":"application/json"},body:JSON.stringify({project,previous,route})});
      dirty=false;project=undefined;
      if(seq===generation){windowRender(s);message.textContent="Applied. Save on the panel to keep clock routing.";}
    }catch(err){message.textContent=err.message+" · Reload to check current routing.";}
    finally{busy=false;--pending;if(lastView)show(lastView);}
  };
  return {load,show,description};
})();

const gpioOutputs=(()=>{
  const fields=el("gpio-output-lines"), apply=el("gpio-output-apply"), reload=el("gpio-output-reload"), status=el("gpio-output-status");
  let project,previous,dirty=false,busy=false;
  function setup(resolutions){
    for(let line=1;line<=8;line++){
      const label=node("label","Line "+line), select=node("select");
      function option(name,value){const o=node("option",name);o.value=JSON.stringify(value);select.append(o);}
      option("Off","off");option("Transport running","transport");
      for(const kind of ["gate","trigger"]){
        for(let ch=1;ch<=8;ch++)option("Instrument "+ch+" "+kind,{[kind]:ch});
      }
      for(const ppqn of resolutions)option("Clock · "+ppqn+" PPQN",{clock:ppqn});
      select.onchange=()=>{dirty=true;status.textContent="Staged changes";show(lastView);};
      label.append(select);fields.append(label);
    }
  }
  function reset(s){
    project=s.project;previous=s.gpio_outputs;
    fields.querySelectorAll("select").forEach((select,i)=>select.value=JSON.stringify(previous[i]));
    dirty=false;status.textContent="";
  }
  function show(s){
    if(el("gpio-outputs").hidden)return;
    const changed=JSON.stringify(previous)!==JSON.stringify(s.gpio_outputs);
    if(project!==s.project || (!dirty && changed))reset(s);
    const stale=dirty && changed;
    fields.disabled=reload.disabled=busy;apply.disabled=busy || !dirty || stale;
    if(stale)status.textContent="Output assignments changed. Reload before applying edits.";
  }
  reload.onclick=()=>{reset(lastView);show(lastView);};
  el("gpio-output-form").onsubmit=async event=>{
    event.preventDefault();if(busy || !dirty)return;
    const route=Array.from(fields.querySelectorAll("select"),s=>JSON.parse(s.value));
    const seq=++generation;busy=true;++pending;show(lastView);
    try{
      const s=await api("/api/channel/"+channel+"/gpio-outputs",{method:"POST",headers:{"Content-Type":"application/json"},body:JSON.stringify({project,previous,route})});
      project=undefined;dirty=false;
      if(seq===generation){windowRender(s);status.textContent="Applied.";}
    }catch(e){status.textContent=e.message;}
    finally{busy=false;--pending;if(lastView)show(lastView);}
  };
  return {show,setup};
})();
