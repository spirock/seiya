// The prepared desktop keeps its bound model; Ollama choices open a separate mode.
(() => {
 const form=$('form'), controls=$('send').parentNode;
 const build=(tag,className)=>{const el=document.createElement(tag);el.className=className;return el;};
 const popup=(label,text)=>{
  const details=build('details','seiya-composer-popup'), summary=build('summary','seiya-composer-chip');
  summary.setAttribute('aria-label',label);
  summary.textContent=text;
  const panel=build('div','seiya-composer-menu');
  details.append(summary,panel);
  details.addEventListener('keydown',event=>{
   if(event.key==='Escape'&&details.open){event.preventDefault();details.open=false;summary.focus();}
  });
  return {details,panel};
 };
 form.classList.add('seiya-compact-composer');
 $('prompt').placeholder='Escribe un mensaje…';
 const extras=popup('Acciones del chat','+');
 const models=popup('Cerebro del chat',`${seiyaComposerBrain} ⌄`);
 models.details.querySelector('summary').setAttribute('translate','no');
 const note=build('p','');note.textContent='Cerebro del perfil activo';
 const links=build('div','seiya-composer-models');links.setAttribute('aria-label','Modelos locales en Ollama');
 const modelStatus=build('p','');modelStatus.setAttribute('role','status');
 const refresh=build('button','');refresh.type='button';refresh.textContent='Actualizar modelos';
 models.panel.append(note,links,modelStatus,refresh);
 let loading=false,loaded=false;
 async function list(){
  if(loading)return;
  loading=true;refresh.disabled=true;modelStatus.textContent='Buscando modelos locales…';
  try{
   const response=await fetch(new URL('api/ollama/models',seiyaModelsBase.href),{credentials:'same-origin',cache:'no-store',redirect:'error'});
   const inventory=await response.json();
   if(!response.ok||!Array.isArray(inventory.models))throw Error();
   links.replaceChildren();
   for(const name of inventory.models){
    if(typeof name!=='string'||!name||name.length>200)continue;
    const url=new URL('ollama/chat',seiyaModelsBase.href);url.searchParams.set('model',name);
    const link=build('a','');link.href=url.href;link.target='_blank';link.rel='noopener noreferrer';link.textContent=name;link.setAttribute('translate','no');links.append(link);
   }
   modelStatus.textContent=links.childElementCount?'Ollama · Solo chat':'No hay modelos locales en Ollama.';
   loaded=true;
  }catch{links.replaceChildren();modelStatus.textContent='Abre Ollama para ver tus modelos.';}
  finally{loading=false;refresh.disabled=false;}
 }
 refresh.onclick=list;
 models.details.addEventListener('toggle',()=>{if(models.details.open){extras.details.open=false;if(!loaded)list();}});
 extras.details.addEventListener('toggle',()=>{if(extras.details.open)models.details.open=false;});
 for(const name of ['storageStatus','runtimeStatus','checkRuntime']){
  const node=document.getElementById(name);if(node)extras.panel.append(node);
 }
 const notice=form.parentNode.querySelector('.notice');if(notice)extras.panel.append(notice);
 const policy=controls.querySelector('.storage-note');if(policy)extras.panel.append(policy);
 for(const node of [typeof seiyaImageToggle==='undefined'?null:seiyaImageToggle,typeof seiyaRecoverText==='undefined'?null:seiyaRecoverText,typeof seiyaRecoverChatImage==='undefined'?null:seiyaRecoverChatImage]){
  if(node)extras.panel.append(node);
 }
 if(typeof seiyaSetImageMode==='function'){
  const mode=build('span','seiya-composer-mode');mode.hidden=true;mode.textContent='Imagen';
  controls.prepend(mode);
  const setMode=seiyaSetImageMode;
  seiyaSetImageMode=function(value){setMode(value);mode.hidden=!value;extras.details.open=false;if(!value)$('prompt').placeholder='Escribe un mensaje…';$('prompt').focus();};
 }
 controls.insertBefore(extras.details,$('send'));
 controls.insertBefore(models.details,$('send'));
})();
