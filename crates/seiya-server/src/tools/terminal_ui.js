// Only this manual panel connects to the PTY; it does not feed the chat.
(() => {
 const launch=document.createElement('button');
 launch.type='button';launch.textContent='Terminal';
 seiyaActionsMenu.append(launch);
 const panel=document.createElement('section');
 panel.hidden=true;panel.setAttribute('aria-label','Terminal del proyecto');
 const header=document.createElement('div'), label=document.createElement('strong');
 label.textContent='Terminal';
 const close=document.createElement('button');
 close.type='button';close.textContent='Cerrar terminal';
 const status=document.createElement('p');status.setAttribute('role','status');
 const display=document.createElement('div');
 Object.assign(panel.style,{maxWidth:'780px',margin:'1rem auto'});
 Object.assign(display.style,{height:'clamp(160px,35dvh,360px)',minWidth:'0'});
 header.append(label,close);panel.append(header,status,display);
 $('scroll').append(panel);
 let socket, terminal, fit, resize, workspaceId, busy=false, assets;
 function loadScript(name) {
  return new Promise((resolve,reject)=>{
   const script=document.createElement('script');
   script.src=`tools/terminal-assets/${name}`;script.onload=resolve;script.onerror=reject;
   document.head.append(script);
  });
 }
 function loadAssets() {
  if(assets)return assets;
  const css=document.createElement('link');
  css.rel='stylesheet';css.href='tools/terminal-assets/xterm.css';document.head.append(css);
  assets=loadScript('xterm.js').then(()=>loadScript('fit.js')).catch(error=>{
   css.remove();assets=null;throw error;
  });
  return assets;
 }
 function clear() {
  const existing=socket;socket=null;existing?.close();
  workspaceId=null;
  resize?.disconnect();resize=null;
  terminal?.dispose();terminal=null;
  panel.hidden=true;display.replaceChildren();
 }
 close.onclick=()=>{clear();seiyaActionsTitle.focus();};
 globalThis.addEventListener('pagehide',clear);
 launch.onclick=async()=>{
  if(busy)return;
  seiyaActions.open=false;
  const chat=activeChat();
  if(socket&&socket.readyState<WebSocket.CLOSING){
   if(chat?.workspace?.id===workspaceId)terminal?.focus();
   else status.textContent='Cierra esta terminal para abrir la del workspace actual.';
   return;
  }
  clear();busy=true;launch.disabled=true;
  panel.hidden=false;close.disabled=true;status.textContent='Elige la carpeta del proyecto…';
  let workspace;
  try{
   workspace=chat?.workspace ?? await seiyaSelectWorkspace(chat);
   const {project}=await seiyaTextRequest({operation:'terminal_project',workspace:workspace.id});
   if(typeof project?.id!=='string'||typeof project?.path!=='string')throw Error('La carpeta no se pudo comprobar.');
   status.textContent='Abriendo shell local…';
   await loadAssets();
   terminal=new Terminal({cursorBlink:false,scrollback:2000,theme:{background:'#181818',foreground:'#ececec'}});
   fit=new FitAddon.FitAddon();
   terminal.loadAddon(fit);terminal.open(display);fit.fit();
   const url=new URL(`api/tools/terminal/${encodeURIComponent(project.id)}`,location.href);
   url.protocol=url.protocol==='https:'?'wss:':'ws:';
   const ws=new WebSocket(url);
   socket=ws;ws.binaryType='arraybuffer';
   workspaceId=workspace.id;
   let ended=false;
   const sendSize=()=>{
    if(socket!==ws||ws.readyState!==WebSocket.OPEN)return;
    fit.fit();
    ws.send(JSON.stringify({cols:Math.min(500,Math.max(2,terminal.cols)),rows:Math.min(400,Math.max(2,terminal.rows))}));
   };
   terminal.onData(text=>{
    if(socket!==ws||ws.readyState!==WebSocket.OPEN)return;
    const bytes=new TextEncoder().encode(text);
    if(bytes.length+ws.bufferedAmount>256*1024){status.textContent='Entrada demasiado grande. Pega fragmentos más pequeños.';return;}
    for(let i=0;i<bytes.length;i+=8192)ws.send(bytes.subarray(i,i+8192));
   });
   ws.onopen=()=>{
    if(socket!==ws)return;
    status.textContent=project.path;
    resize=new ResizeObserver(sendSize);resize.observe(display);
    sendSize();terminal.focus();
   };
   ws.onmessage=event=>{
    if(socket!==ws)return;
    if(event.data instanceof ArrayBuffer){terminal.write(new Uint8Array(event.data));return;}
    const result=JSON.parse(event.data);
    if(result.type==='exit'){ended=true;status.textContent=`La terminal terminó con código ${result.code}.`;}
    if(result.type==='failed'){ended=true;status.textContent='No se pudo iniciar el shell en esta carpeta.';}
   };
   ws.onclose=()=>{
    if(socket!==ws)return;
    resize?.disconnect();
    if(!ended)status.textContent='Conexión de la terminal cerrada.';
   };
   ws.onerror=()=>{if(socket===ws){ended=true;status.textContent='No se pudo conectar. Cierra cualquier terminal de Seiya abierta e inténtalo de nuevo.';}};
   panel.scrollIntoView({block:'end'});
  }catch(error){
   if(error.message==='text_project_changed')seiyaForgetWorkspace(chat,workspace);
   status.textContent=error.message==='text_project_changed'?'El workspace caducó. Vuelve a elegirlo.'
    :error.message==='text_picker_cancelled'?'No se eligió ningún workspace.':'No se pudo abrir la terminal.';
  }
  finally{busy=false;launch.disabled=false;close.disabled=false;}
 };
})();
