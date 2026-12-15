const chainEditor=(()=>{
  const step=el("chain-step"),fields=el("chain-fields"),msg=text=>el("chain-message").textContent=text;
  let project=null,previous=[],draft=[],index=0,dirty=false,busy=false;
  const equal=(a,b)=>JSON.stringify(a)===JSON.stringify(b);
  const rows=[["slot","Scene slot",1,4],["hold_bars","Hold bars",1,64],["fade_bars","Fade bars",0,64],["curve","Fade curve"],
    ["repeats","Repeats",1,64],["advance_chance","Advance chance (%)",0,100],["follow","Follow"]];
  const choices={follow:[["Next","Next"],["Restart","Restart"],["Stop","Stop"]],
    curve:[["Linear","Linear"],["EaseIn","Ease in"],["EaseOut","Ease out"]]};
  function mark(){dirty=true;msg("Staged changes");}
  function draw(){
    index=Math.min(index,Math.max(0,draft.length-1));step.replaceChildren();fields.replaceChildren();
    draft.forEach((s,i)=>{const o=node("option",(i+1)+" · Scene "+s.slot);o.value=i;step.append(o);});
    step.value=index;step.disabled=!draft.length;
    if(draft.length)for(const [key,label,min,max] of rows){
      const wrap=node("label",label),input=node(choices[key]?"select":"input");
      input.setAttribute("aria-label",label);
      if(choices[key])for(const [value,title] of choices[key]){const opt=node("option",title);opt.value=value;input.append(opt);}
      else{input.type="number";input.min=min;input.max=max;input.required=true;}
      input.value=draft[index][key];
      input.oninput=()=>{
        draft[index][key]=choices[key]?input.value:input.valueAsNumber;
        if(key==="slot")step.selectedOptions[0].textContent=(index+1)+" · Scene "+input.value;
        mark();buttons(lastView);
      };
      wrap.append(input);fields.append(wrap);
    }
    el("chain-add").disabled=draft.length>=16;el("chain-remove").disabled=!draft.length;
    el("chain-up").disabled=index===0;el("chain-down").disabled=index+1>=draft.length;
  }
  step.onchange=()=>{index=step.selectedIndex;draw();};
  function tool(id,label,action){
    const b=node("button",label);b.type="button";b.id="chain-"+id;
    b.onclick=()=>{action();mark();draw();buttons(lastView);};el("chain-tools").append(b);
  }
  tool("add","Insert step",()=>{if(draft.length)++index;draft.splice(index,0,{slot:1,hold_bars:1,fade_bars:0,curve:"Linear",repeats:1,advance_chance:100,follow:"Next"});});
  tool("remove","Remove step",()=>draft.splice(index,1));
  function move(to){const [item]=draft.splice(index,1);draft.splice(to,0,item);index=to;}
  tool("up","Move earlier",()=>move(index-1));tool("down","Move later",()=>move(index+1));
  function buttons(s){
    const running=Boolean(s.chain_run), stale=dirty && !equal(previous,s.chain);
    el("chain-controls").disabled=busy || running;
    el("chain-apply").disabled=!dirty || stale;
    el("chain-start").disabled=busy || running || dirty || !draft.length || draft.some(x=>!s.scenes[x.slot-1]?.scope);
    el("chain-stop").disabled=busy || !running;
    if(stale)msg("The chain changed. Reload it before editing.");
  }
  function show(s){
    if(el("scene-editor").hidden)return;
    if(project!==s.project || (!dirty && !equal(previous,s.chain))){
      project=s.project;previous=s.chain;draft=structuredClone(previous);dirty=false;draw();msg("");
    }
    el("chain-playback").textContent=s.chain_run?(s.chain_step?"Playing step "+s.chain_step:"Waiting for next bar"):"Stopped";
    buttons(s);
  }
  async function submit(action){
    if(!lastView || busy)return;
    const s=lastView,body={action,project:s.project,run:s.chain_run,previous};
    if(action==="replace"){
      const invalid=draft.findIndex(x=>rows.some(([k,,min,max])=>min!=null && (!Number.isInteger(x[k]) || x[k]<min || x[k]>max)));
      if(invalid>=0){index=invalid;draw();el("chain-form").reportValidity();return;}
      body.steps=draft;
    }
    const seq=++generation,url="/api/channel/"+channel;busy=true;++pending;buttons(s);
    try{
      const result=action==="reload"?await api(url):await api(url+"/chain",{method:"POST",headers:{"Content-Type":"application/json"},body:JSON.stringify(body)});
      if(action==="reload" || action==="replace"){project=null;dirty=false;}
      if(seq===generation){windowRender(result);msg({start:"Queued.",stop:"Stopped.",replace:"Applied.",reload:"Reloaded."}[action]);}
    }catch(e){msg(e.message+" · Check the current chain before retrying.");}
    finally{busy=false;--pending;if(lastView)buttons(lastView);}
  }
  el("chain-form").onsubmit=e=>{e.preventDefault();submit("replace");};
  for(const action of ["start","stop","reload"])el("chain-"+action).onclick=()=>submit(action);
  return {show};
})();
