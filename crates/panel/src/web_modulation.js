// Each matrix cell is a persisted instrument route. Apply sends one compare-and-set.
const routing = (() => {
  let options, slot=0, selected="", matrixKey="", baseline=null, draft=null, dirty=false, busy=false;
  const drafts=new Map();
  const same=(a,b)=>JSON.stringify(a)===JSON.stringify(b);
  function choices(pairs) {
    const input=node("select");
    for(const [key,name] of pairs) { const o=node("option",name); o.value=key; input.append(o); }
    return input;
  }
  function number(min,max,step=1) {
    const input=node("input"); input.type="number"; input.min=min; input.max=max; input.step=step; return input;
  }
  function drawForm() {
    const fields=el("route-fields"); fields.replaceChildren();
    const route=draft;
    function field(label,input,value,update,redraw=false) {
      const wrap=node("label",label); input.setAttribute("aria-label",label); input.value=value; wrap.append(input); fields.append(wrap);
      input.oninput=()=>{
        dirty=true;
        if(input.validity.valid && input.value!=="") update(input.value);
        el("route-apply").disabled=busy;
        if(redraw) drawForm();
      };
      if(input.type==="number") input.required=true;
    }
    const pick=(title,key,pairs,redraw=false)=>field(title,choices(pairs),route[key],v=>route[key]=v,redraw);
    const scalar=(title,key,min,max)=>field(title,number(min,max),route[key],v=>route[key]=Number(v));
    const toggle=(title,key,off,on)=>field(title,choices([[0,off],[1,on]]),Number(route[key]),v=>route[key]=v==="1");
    pick("Source","source",options.sources,true);
    pick("Destination","target",options.targets);
    scalar("Depth (%)","depth",-100,100);scalar("Offset (%)","offset",-100,100);
    toggle("Route state","enabled","Bypassed","Enabled");
    toggle("Polarity","unipolar","Bipolar","Unipolar");
    pick("Response curve","curve",options.curves);pick("Combine","combine",options.combinations);
    field("Slew (ms)",choices(options.slew.map(x=>[x,x])),route.slew_ms??0,v=>route.slew_ms=Number(v));
    const limits=route.limits??[0,100];
    for(const [i,label] of ["Minimum (%)","Maximum (%)"].entries())
      field(label,number(0,100),limits[i],v=>{route.limits??=[0,100];route.limits[i]=Number(v);});
    field("Cycle (beats or gesture units)",choices(options.periods.map(x=>[x,x])),route.beats,v=>route.beats=Number(v));
    if(["EnigmaRegister","AnalogTap","GeneratorPitch"].includes(route.source)) {
      const voices=[[0,"Follow instrument"],...Array.from({length:options.voices},(_,i)=>[i+1,(i+1)+" · "+(lastView.channels[i]??"Inactive")])];
      field("Source instrument",choices(voices),(route.generator_voice??-1)+1,v=>{
        if(Number(v)) route.generator_voice=Number(v)-1; else delete route.generator_voice;
      });
    }
    if(["CvInput","GateInput"].includes(route.source)) field("Input jack",number(1,8),route.input_port??1,v=>route.input_port=Number(v));
    if(route.source==="ClockPulse") field("Clock division",choices(options.rates),route.clock_rate??"Auto",v=>route.clock_rate=v);
    if(["Adsr","AttackDecay"].includes(route.source)){
      const envelope=route.envelope??options.envelope;
      ["Attack (ms)","Decay (ms)","Sustain (%)","Release (ms)"].forEach((label,i)=>{
        if(route.source==="AttackDecay" && i>1) return;
        const scale=i===2?1:10;
        field(label,number(0,i===2?100:2550,scale),envelope[i]*scale,v=>{
          route.envelope??=[...options.envelope];route.envelope[i]=Number(v)/scale;
        });
      });
    }
    if(["Steps","Function"].includes(route.source)){
      const steps=route.steps??options.steps;
      field("Point count",number(1,16),steps.length,v=>{route.steps??=structuredClone(options.steps);route.steps.length=Number(v);});
      for(let i=0;i<16;i++) field("Point "+(i+1)+" (%)",number(0,100),steps.levels[i],v=>{
        route.steps??=structuredClone(options.steps);route.steps.levels[i]=Number(v);
      });
    }
  }
  function reset(s) {
    drafts.delete(selected);baseline=s.routes[channel-1][slot];draft=structuredClone(baseline);dirty=false;
    el("route-message").textContent="";drawForm();el("route-apply").disabled=true;
  }
  function show(s) {
    if(el("routing").hidden || !options) return;
    const key=JSON.stringify([s.channels,s.routes,channel,slot]);
    if(matrixKey!==key){
      matrixKey=key;
      el("route-matrix").replaceChildren(...s.routes.map((pair,i)=>{
        const row=node("div");row.className="route-row";row.append(node("strong",(i+1)+" · "+s.channels[i]));
        pair.forEach((r,j)=>{
          const name=options.sources.find(([v])=>v===r.source)[1];
          const dest=options.targets.find(([v])=>v===r.target)[1];
          const b=node("button",(j?"B":"A")+" · "+name+(r.source==="Off"?"":" → "+dest)+(r.enabled?"":" (bypassed)"));
          b.setAttribute("aria-pressed",String(i+1===channel&&j===slot));b.dataset.channel=i+1;b.dataset.slot=j+1;
          b.onclick=()=>{
            if(busy)return;
            channel=i+1;slot=j;++generation;build();showView();
          };
          row.append(b);
        });return row;
      }));
    }
    const id=JSON.stringify([s.project,channel,slot]);
    el("route-heading").textContent=s.channels[channel-1]+" · Route "+(slot?"B":"A");
    const current=s.routes[channel-1][slot];
    const offset=s.route_offsets[channel-1][slot];
    el("route-offset").textContent=offset==null?"Live displacement: —":"Live displacement: "+(offset>0?"+":"")+offset+" "+(catalog.find(p=>p.id===current.target)?.unit??"");
    if(selected!==id){
      if(dirty) drafts.set(selected,{baseline,draft});
      selected=id;
      if(drafts.has(id)){
        ({baseline,draft}=drafts.get(id));drafts.delete(id);dirty=true;drawForm();el("route-apply").disabled=false;el("route-message").textContent="";
      }else reset(s);
    }else if(!dirty && !same(baseline,current))reset(s);
    if(dirty && !same(baseline,current)) el("route-message").textContent="This route changed on the panel. Reload it before applying edits.";
  }
  function showView(){if(lastView) windowRender(lastView);refresh();}
  async function load(){ options=await api("/api/route-options"); }
  el("route-reload").onclick=async()=>{
    if(busy || !lastView)return;
    const seq=++generation;busy=true;++pending;el("route-controls").disabled=true;
    try{
      const result=await api("/api/channel/"+channel);
      if(seq===generation){dirty=false;selected="";drafts.delete(JSON.stringify([result.project,channel,slot]));windowRender(result);}
    }catch(e){el("route-message").textContent=e.message;}
    finally{--pending;busy=false;el("route-controls").disabled=false;}
  };
  el("route-form").onsubmit=async event=>{
    event.preventDefault();if(!dirty || busy)return;
    if(draft.limits && draft.limits[0]>draft.limits[1]){
      el("route-message").textContent="Minimum must be at or below maximum.";return;
    }
    const target=channel, id=selected, seq=++generation; busy=true;++pending;el("route-controls").disabled=true;
    try{
      const result=await api("/api/channel/"+target+"/route",{method:"POST",headers:{"Content-Type":"application/json"},
        body:JSON.stringify({slot:slot+1,previous:baseline,route:draft})});
      if(seq===generation){dirty=false;selected="";windowRender(result);el("route-message").textContent="Applied.";}
    }catch(e){if(selected===id)el("route-message").textContent=e.message+" · Reload the route to see its current settings.";}
    finally{--pending;busy=false;el("route-controls").disabled=false;}
  };
  return {load,show};
})();
