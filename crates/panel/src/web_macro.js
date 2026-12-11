const macroEditor = (() => {
  let options, key, previous, draft, dirty=false, busy=false;
  const drafts=new Map(), bank=()=>el("macro-bank").selectedIndex;
  const message=text=>{el("macro-message").textContent=text;};
  function field(parent,label,object,property,type,choices) {
    const wrap=node("label",label), input=node(choices?"select":"input");
    input.setAttribute("aria-label",label);
    if(choices) {
      for(const [id,name] of choices) {const o=node("option",name);o.value=id;input.append(o);}
    } else {
      input.type=type;
      if(type==="number"){input.min=0;input.max=100;input.required=true;}
      if(type==="text"){input.required=true;input.maxLength=16;}
    }
    if(type==="checkbox") input.checked=object[property]; else input.value=object[property];
    input.oninput=()=>{
      object[property]=type==="checkbox"?input.checked:type==="number"?Number(input.value):input.value;
      dirty=true;message("Staged changes");
    };
    wrap.append(input);parent.append(wrap);
  }
  function button(parent,label,click) {
    const b=node("button",label);b.type="button";b.onclick=click;parent.append(b);return b;
  }
  function draw(){
    const host=el("macro-fields");host.replaceChildren();
    const change=()=>{dirty=true;draw();message("Staged changes");};
    const presets=node("div");host.append(presets);
    for(const preset of options.templates) button(presets,preset.name,()=>{draft=structuredClone(preset);change();});
    field(host,"Bank name",draft,"name","text");field(host,"Bank enabled",draft,"enabled","checkbox");
    field(host,"Macro value (%)",draft,"value","number");
    draft.bindings.forEach((b,i)=>{
      const row=node("fieldset");host.append(row);row.append(node("legend","Mapping "+(i+1)));
      field(row,"Enabled",b,"enabled","checkbox");
      const voices=Array.from({length:options.voices},(_,v)=>[v,(v+1)+" · "+(lastView.channels[v]??"Inactive")]);
      field(row,"Instrument",b,"voice","number",voices);field(row,"Destination",b,"target","text",options.targets);
      field(row,"Start (%)",b,"start","number");field(row,"End (%)",b,"end","number");field(row,"Curve",b,"curve","text",options.curves);
      button(row,"Remove mapping",()=>{draft.bindings.splice(i,1);change();});
    });
    button(host,"Add mapping",()=>{
      draft.bindings.push({enabled:false,voice:channel-1,target:options.targets[0][0],start:0,end:100,curve:options.curves[0][0]});change();
    }).disabled=draft.bindings.length>=options.limit;
  }
  function show(s){
    if(el("macro-editor").hidden || !options)return;
    const id=JSON.stringify([s.project,bank()]), current=s.macros[bank()];
    if(key!==id || (!dirty && JSON.stringify(previous)!==JSON.stringify(current))){
      if(key!==id && dirty)drafts.set(key,{previous,draft});
      key=id;dirty=drafts.has(id);
      if(dirty){({previous,draft}=drafts.get(id));drafts.delete(id);}
      else{previous=current;draft=structuredClone(current??{name:"Macro "+el("macro-bank").value,enabled:true,value:0,bindings:[]});}
      draw();message(dirty?"Staged changes":"");
    }
    if(dirty && JSON.stringify(previous)!==JSON.stringify(current))message("The bank changed. Reload to edit its current mappings.");
  }
  el("macro-bank").onchange=()=>{if(lastView)show(lastView);};
  async function submit(reload,perform){
    if(busy || !lastView)return;
    busy=true;el("macro-controls").disabled=true;el("macro-bank").disabled=true;
    ++pending;const seq=++generation, id=key, url="/api/channel/"+channel;
    try{
      const result=reload?await api(url):await api(url+"/macro",{method:"POST",headers:{"Content-Type":"application/json"},
        body:JSON.stringify({project:lastView.project,bank:bank()+1,previous,updated:draft,perform})});
      drafts.delete(id);
      if(key===id){key=null;dirty=false;}
      if(seq===generation){windowRender(result);message(reload?"Reloaded.":perform?"Performed.":"Applied.");}
    }catch(e){message(e.message+" · Reload bank to check its current settings.");}
    finally{busy=false;--pending;el("macro-controls").disabled=false;el("macro-bank").disabled=false;}
  }
  el("macro-reload").onclick=()=>submit(true,false);
  el("macro-form").onsubmit=e=>{e.preventDefault();submit(false,e.submitter===el("macro-perform"));};
  return {show,load:async()=>{options=await api("/api/macro-options");}};
})();
