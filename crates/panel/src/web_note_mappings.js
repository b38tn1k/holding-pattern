function outputEditor({kind, ports, canAdd, makeRoute, drawFields, invalid, noun}){
  const element=suffix=>el(kind+"-"+suffix), source=element("source"),fields=element("fields"),add=element("add"),apply=element("apply");
  const routesOf=s=>s[kind+"_routes"],adapter=s=>s.audio?.[kind+"_output"]?.config;
  let project,previous,draft=[],dirty=false,busy=false;
  const message=text=>element("message").textContent=text;
  const defaults=s=>adapter(s)?.routes??[];
  function buttons(s){
    const stale=dirty && JSON.stringify(previous)!==JSON.stringify(routesOf(s));
    source.disabled=busy;add.disabled=busy || source.value==="host" || !canAdd(draft);
    apply.disabled=busy || !dirty || stale;element("reload").disabled=busy;
    if(stale)message("Routing changed. Reload before applying edits.");
  }
  function changed(){dirty=true;message("Staged changes");buttons(lastView);}
  function draw(){
    fields.replaceChildren();
    const inherited=source.value==="host";
    draft.forEach((route,i)=>{
      const group=node("fieldset");group.disabled=inherited || busy;group.append(node("legend",noun+" "+(i+1)));
      function number(label,min,max,value,set){
        const wrap=node("label",label),input=node("input");input.type="number";input.required=true;
        input.min=min;input.max=max;input.value=value??"";input.setAttribute("aria-label",label);
        input.oninput=()=>{set(Number.isInteger(input.valueAsNumber)?input.valueAsNumber:null);changed();};
        wrap.append(input);group.append(wrap);
      }
      drawFields(route,group,number,()=>{changed();draw();});
      const remove=node("button","Remove "+noun.toLowerCase());remove.type="button";
      remove.onclick=()=>{draft.splice(i,1);changed();draw();};group.append(remove);fields.append(group);
    });
  }
  function reset(s){
    project=s.project;previous=routesOf(s);source.value=previous===null?"host":"project";
    draft=structuredClone(previous??defaults(s));dirty=false;message("");draw();
  }
  function show(s){
    if(element("editor").hidden)return;
    if(project!==s.project || (!dirty && JSON.stringify(previous)!==JSON.stringify(routesOf(s))))reset(s);
    const address=adapter(s)?.address;
    element("destination").textContent=address?"Adapter destination · "+address:"Adapter offline · Routes can still be saved";
    buttons(s);
  }
  source.onchange=()=>{if(source.value==="host")draft=structuredClone(defaults(lastView));changed();draw();};
  add.onclick=()=>{
    const used=new Set(ports(draft));
    const free=[1,2,3,4,5,6,7,8].filter(port=>!used.has(port));
    draft.push(makeRoute(free));changed();draw();
  };
  element("reload").onclick=()=>{if(lastView){reset(lastView);buttons(lastView);message("Reloaded.");}};
  element("form").onsubmit=async e=>{
    e.preventDefault();if(!lastView || busy)return;
    const inherit=source.value==="host",routes=inherit?[]:draft;
    const used=ports(routes);
    if(new Set(used).size!==used.length){message("Choose distinct output ports.");return;}
    const error=invalid(routes);if(error){message(error);return;}
    const seq=++generation;busy=true;++pending;draw();buttons(lastView);
    try{
      const s=await api("/api/channel/"+channel+"/"+kind+"-mappings",{method:"POST",headers:{"Content-Type":"application/json"},
        body:JSON.stringify({project,previous,inherit,routes})});
      dirty=false;project=undefined;
      if(seq===generation){windowRender(s);message("Applied. Save on the panel to keep this routing.");}
    }catch(err){message(err.message+" · Reload to check current routing.");}
    finally{busy=false;--pending;draw();if(lastView)buttons(lastView);}
  };
  return {show};
}

const notePorts=routes=>routes.flatMap(r=>[r.pitch_port,r.trigger_port,...(r.gate_port?[r.gate_port]:[])]);
const noteEditor=outputEditor({
  kind:"note",noun:"Output pair",ports:notePorts,canAdd:routes=>routes.length<4 && new Set(notePorts(routes)).size<=6,
  makeRoute:free=>({channel,pitch_port:free[0],trigger_port:free[1],zero_note:36,mv_per_octave:1000}),
  invalid:routes=>routes.some(r=>r.mv_per_octave===0)?"Choose a nonzero octave calibration.":"",
  drawFields(route,group,number){
    for(const [key,label,min,max] of [["channel","Instrument",1,8],["pitch_port","Pitch port",1,8],["trigger_port","Trigger port",1,8],
      ["gate_port","Gate port (0 = off)",0,8],["zero_note","Zero-volt note",0,127],["mv_per_octave","mV per octave",-32768,32767]]){
      number(label,min,max,route[key]??(key==="gate_port"?0:null),v=>route[key]=v);
    }
  }
});
const cvEditor=outputEditor({
  kind:"cv",noun:"CV output",ports:routes=>routes.map(r=>r.port),canAdd:routes=>routes.length<8,
  makeRoute:free=>({port:free[0],channel,source:{parameter:"voice.pan"},range:[-100,100],millivolts:[-5000,5000]}),
  invalid:routes=>routes.some(r=>r.range[0]>=r.range[1])?"Input minimum must be below maximum.":"",
  drawFields(r,group,number,redraw){
    number("Output port",1,8,r.port,v=>r.port=v);number("Instrument",1,8,r.channel,v=>r.channel=v);
    const label=node("label","CV source"),select=node("select");
    for(const [id,name] of [...catalog.map(p=>[p.id,p.name]),["1","Mod route 1"],["2","Mod route 2"]]){
      const option=node("option",name);option.value=id;select.append(option);
    }
    select.value=String(r.source.parameter??r.source.route);
    select.onchange=()=>{
      const param=catalog.find(p=>p.id===select.value);
      r.source=param?{parameter:param.id}:{route:Number(select.value)};r.range=param?[param.min,param.max]:[-100,100];redraw();
    };
    label.append(select);group.append(label);
    for(const [key,index,label] of [["range",0,"Input minimum"],["range",1,"Input maximum"],["millivolts",0,"Start mV"],["millivolts",1,"End mV"]]){
      number(label,-32768,32767,r[key][index],v=>r[key][index]=v);
    }
  }
});
