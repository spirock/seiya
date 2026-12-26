// The query comes from an explicit user action; results never enter model tools.
(() => {
 const launch=document.createElement('button');
 launch.type='button';launch.textContent='Buscar en Internet';
 seiyaActionsMenu.append(launch);
 const panel=document.createElement('section');
 panel.hidden=true;panel.setAttribute('aria-label','Buscar en Internet');
 const form=document.createElement('form');
 const label=document.createElement('label');
 label.textContent='Consulta que se enviará a DuckDuckGo';
 const input=document.createElement('input');
 input.name='query';input.maxLength=300;input.required=true;input.autocomplete='off';
 label.append(input);
 const submit=document.createElement('button');
 submit.textContent='Buscar en DuckDuckGo';
 const close=document.createElement('button');
 close.type='button';close.textContent='Cerrar búsqueda';
 const status=document.createElement('p');status.setAttribute('role','status');
 const sources=document.createElement('ol');
 form.append(label,submit,close);
 panel.append(form,status,sources);
 $('scroll').prepend(panel);
 let flight;
 close.onclick=()=>{
  flight?.abort();
  panel.hidden=true;
  seiyaActionsTitle.focus();
 };
 launch.onclick=()=>{
  panel.hidden=false;
  seiyaActions.open=false;
  input.focus();
 };
 form.onsubmit=async event=>{
  event.preventDefault();
  const query=input.value.trim();
  if(flight||!query)return;
  const controller=new AbortController();flight=controller;
  const chat=activeId;
  submit.disabled=true;input.disabled=true;
  close.textContent='Dejar de esperar y cerrar';
  sources.replaceChildren();
  status.textContent='Buscando…';
  try{
   const response=await fetch('api/tools/search',{
    method:'POST',credentials:'same-origin',redirect:'error',cache:'no-store',
    headers:{'Content-Type':'application/json'},body:JSON.stringify({query,confirmed:true}),signal:controller.signal,
   });
   if(!response.ok)throw Error();
   const data=await response.json();
   if(activeId!==chat||controller.signal.aborted)return;
   if(!Array.isArray(data.sources))throw Error();
   for(const hit of data.sources){
    if(typeof hit?.url!=='string'||typeof hit.title!=='string'||typeof hit.snippet!=='string')continue;
    let url;try{url=new URL(hit.url);}catch{continue;}
    if(url.protocol!=='https:'||url.username||url.password)continue;
    const item=document.createElement('li'),link=document.createElement('a'),summary=document.createElement('p');
    link.href=url.href;link.rel='noopener noreferrer';link.target='_blank';link.textContent=hit.title||url.hostname;
    summary.textContent=hit.snippet;
    item.append(link,summary);sources.append(item);
   }
   status.textContent=sources.childElementCount?'Resultados de DuckDuckGo · extractos de búsqueda':'No se encontraron fuentes para esta consulta.';
  }catch{
   if(!controller.signal.aborted&&activeId===chat)status.textContent='No se pudo completar la búsqueda. No se repitió la consulta.';
  }finally{
   if(controller.signal.aborted||activeId!==chat)status.textContent='';
   close.textContent='Cerrar búsqueda';flight=null;submit.disabled=false;input.disabled=false;
  }
 };
 const openConversation=openChat;
 openChat=function(id){
  if(!busy&&id!==activeId){flight?.abort();panel.hidden=true;status.textContent='';sources.replaceChildren();}
  openConversation(id);
 };
})();
