async function seiyaTextRequest(frame, endpoint = 'api/tools/text') {
  const response = await fetch(endpoint, {
    method: 'POST', credentials: 'same-origin', redirect: 'error', cache: 'no-store',
    headers: {'Content-Type': 'application/json'}, body: JSON.stringify(frame),
  });
  const result = await response.json();
  if (!response.ok) throw new Error(result.error);
  return result;
}
