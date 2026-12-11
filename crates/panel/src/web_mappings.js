function createMappingEditor(provider){
  const midi=provider==="midi", osc=provider==="osc";
  const field=id=>el((provider==="input"?"mapping-":provider+"-mapping-")+id);
  const stateKey=provider+"_mappings";
  const endpoint="/"+provider+"-mappings";
  const slot=field("slot"),box=field("fields"),msg=text=>field("status").textContent=text;
  let project=null,previous=[],draft=[],index=0,busy=false,dirty=false;
  function changed(){dirty=true;msg("Staged changes");buttons(lastView);}
  function buttons(s){
    const stale=dirty && JSON.stringify(previous)!==JSON.stringify(s[stateKey]);
    field("apply").disabled=busy || !dirty || stale;
    field("add").disabled=busy || draft.length>=64;
    field("remove").disabled=slot.disabled=busy || !draft.length;
    field("reload").disabled=box.disabled=busy;
    if(stale)msg("Mappings changed on the panel. Reload before applying edits.");
  }
  function draw(s){
    index=Math.min(index,Math.max(0,draft.length-1));box.replaceChildren();slot.replaceChildren();
    draft.forEach((m,i)=>{const o=node("option","Mapping "+(i+1));o.value=i;slot.append(o);});slot.value=index;
    const m=draft[index];if(!m)return;
    function select(label,value,choices,write){
      const wrap=node("label",label),control=node("select");control.setAttribute("aria-label",label);
      for(const [id,name] of choices){const o=node("option",name);o.value=id;control.append(o);}
      control.value=value;control.onchange=()=>{write(control.value);changed();draw(lastView);};wrap.append(control);box.append(wrap);
    }
    function number(label,value,min,max,write,step=1){
      const wrap=node("label",label),control=node("input");control.type="number";control.required=true;
      control.step=step;if(min!=null)control.min=min;if(max!=null)control.max=max;control.value=value??"";control.setAttribute("aria-label",label);
      control.oninput=()=>{write(Number.isFinite(control.valueAsNumber)?control.valueAsNumber:null);changed();};wrap.append(control);box.append(wrap);
    }
    if(osc){
      const label=node("label","OSC address"),control=node("input");
      control.type="text";control.required=true;control.maxLength=240;control.value=m.address;
      control.oninput=()=>{m.address=control.value;changed();};label.append(control);box.append(label);
      for(const i of [0,1])number((i?"High":"Low")+" input",m.input[i],null,null,v=>m.input[i]=v,"any");
    }else if(midi){
      select("Message",m.control==="pitch_bend"?"bend":"cc",[["cc","Control change"],["bend","Pitch bend"]],v=>m.control=v==="cc"?{cc:1}:"pitch_bend");
      number("MIDI channel",m.channel,1,16,v=>m.channel=v);
      if(m.control!=="pitch_bend")number("Controller number",m.control.cc,0,127,v=>m.control.cc=v);
    }else{
      select("Input type",m.kind,[["cv","CV"],["gate","Gate"]],v=>{m.kind=v;if(v==="cv")m.millivolts=[0,5000];else delete m.millivolts;});
      number("Input port",m.input,1,8,v=>m.input=v);
    }
    const instrument=midi||osc?"instrument":"channel";
    select("Instrument",m[instrument],Array.from({length:8},(_,i)=>[i+1,(i+1)+" · "+(s.channels[i]??"Inactive")]),v=>m[instrument]=Number(v));
    select("Parameter",m.parameter,catalog.map(p=>[p.id,p.name]),v=>{m.parameter=v;const p=catalog.find(p=>p.id===v);m.output=[p.min,p.max];});
    const p=catalog.find(p=>p.id===m.parameter);
    for(const i of [0,1]){
      if(m.kind==="cv")number((i?"High":"Low")+" input (mV)",m.millivolts[i],-32768,32767,v=>m.millivolts[i]=v);
      number((i?"High":"Low")+" output"+(p.unit?" ("+p.unit+")":""),m.output[i],p.min,p.max,v=>m.output[i]=v);
    }
  }
  function show(s){
    if(field("editor").hidden)return;
    if(project!==s.project || (!dirty && JSON.stringify(previous)!==JSON.stringify(s[stateKey]))){
      project=s.project;previous=s[stateKey];draft=structuredClone(previous);dirty=false;draw(s);msg("");
    }
    buttons(s);
  }
  slot.onchange=()=>{index=slot.selectedIndex;draw(lastView);};
  field("add").onclick=()=>{index=draft.length;draft.push(osc?{address:"/fader/1",input:[0,1],instrument:channel,parameter:"voice.pan",output:[-100,100]}:midi?{channel:1,control:{cc:1},instrument:channel,parameter:"voice.pan",output:[-100,100]}:{kind:"cv",input:1,channel,parameter:"voice.pan",output:[-100,100],millivolts:[0,5000]});changed();draw(lastView);};
  field("remove").onclick=()=>{draft.splice(index,1);changed();draw(lastView);};
  async function submit(reload){
    if(!lastView || busy)return;
    if(!reload)for(const [i,m] of draft.entries()){
      const p=catalog.find(p=>p.id===m.parameter);
      const between=(v,min,max)=>Number.isInteger(v) && v>=min && v<=max;
      if(midi && (!between(m.channel,1,16) || (m.control!=="pitch_bend" && !between(m.control.cc,0,127)))){
        index=i;draw(lastView);msg("Check the MIDI channel and controller number.");return;
      }
      if(osc && (!m.input.every(Number.isFinite) || m.input[0]>=m.input[1])){
        index=i;draw(lastView);msg("Low OSC input must be below high input.");return;
      }
      if((!osc && !midi && !between(m.input,1,8)) || !m.output.every(v=>between(v,p.min,p.max)) ||
         (m.kind==="cv" && (!m.millivolts.every(v=>between(v,-32768,32767)) || m.millivolts[0]>=m.millivolts[1]))){
        index=i;draw(lastView);msg(midi||osc?"Check the output values against the parameter range.":"Check the mapping endpoints and input port. Low CV input must be below high input.");return;
      }
    }
    const seq=++generation,url="/api/channel/"+channel;busy=true;++pending;buttons(lastView);
    try{
      const s=reload?await api(url):await api(url+endpoint,{method:"POST",headers:{"Content-Type":"application/json"},
        body:JSON.stringify({project,previous,mappings:draft})});
      project=null;dirty=false;if(seq===generation){windowRender(s);msg(reload?"Reloaded.":"Applied.");}
    }catch(e){msg(e.message+" · Reload to check the current mappings.");}
    finally{busy=false;--pending;if(lastView)buttons(lastView);}
  }
  field("form").onsubmit=e=>{e.preventDefault();submit(false);};field("reload").onclick=()=>submit(true);
  return {show};
}
const mappingEditor=createMappingEditor("input");
const midiMappingEditor=createMappingEditor("midi");
const oscMappingEditor=createMappingEditor("osc");
