// Explicit, anchored requests use the image broker. Other messages use Ollama.
function seiyaImageIntent(message) {
 const lead = String(message ?? '').trimStart();
 const noun = '(?:(?:una|la|esta|un) )?(?:imagen|ilustración|foto|fotografía|dibujo|retrato|render|image|illustration|photo|drawing)';
 const verb = '(?:crea(?:me)?|créame|crear|genera(?:me)?|genérame|generar|haz(?:me)?|dibuja(?:me)?|dibújame|diseña(?:me)?|create|generate|draw|make)';
 const request = new RegExp(`^(?:(?:por favor[,:]?\\s+|please[,:]?\\s+)?(?:quiero que\\s+|puedes\\s+|¿puedes\\s+|podrías\\s+|¿podrías\\s+|can you\\s+|could you\\s+)?${verb}\\s+${noun}|(?:quiero|necesito|me gustaría|i want|i need)\\s+${noun})(?=\\s|[.:,!?¿¡]|$)`, 'iu');
 const matched = request.exec(lead);
 return Boolean(matched)
   && !/^\s+(?:mental|verbal)\b/iu.test(lead.slice(matched[0].length))
   && !/\b(?:pero no (?:la )?(?:generes|crees)|sin (?:generar(?:la)?|crear(?:la)?))\b/iu.test(lead);
}

const seiyaImageRuntimeError = runtimeError;
runtimeError = function(data, fallback) {
 const messages = {
  images_profile_unavailable:'El motor de imágenes no está disponible. Revisa el modelo y los archivos en Configuración avanzada.',
  images_advanced_host_active:'Las imágenes están abiertas en el perfil avanzado.',
  operation_busy:'Seiya está ocupado. Espera a que termine el turno actual.',
  image_cleanup_unconfirmed:'Hay una ejecución cuyo cierre no se ha confirmado.',
 };
 return Object.hasOwn(messages, data?.error) ? messages[data.error] : seiyaImageRuntimeError(data,fallback);
};

seiyaImageToggle.remove();
seiyaSetImageMode = () => {};
seiyaChatFetch = async function(_headers, payload) {
 const prompt = payload.messages.at(-1)?.content;
 const request = {prompt,width:512,height:512,seed:42};
 const image_job = await seiyaImageRequest({
  operation:'submit', session:payload.image_session, request_id:payload.image_request_id, request,
 });
 return {ok:true,json:async()=>({
  choices:[{message:{content:'Solicitud de imagen registrada. Aquí verás su progreso y, cuando esté lista, la imagen.'}}],
  image_job, swarm:{},
 })};
};
