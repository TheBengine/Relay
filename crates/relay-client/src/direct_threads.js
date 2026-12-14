// Private threads use ordinary Relay replies. Keep the dialog outside the
// virtualized message list so a recycled DOM row cannot retarget a send.
(() => {
  'use strict';
  if (window !== window.top || !['relay.localhost', '127.0.0.1'].includes(location.hostname)) return;
  const selector = '[role="article"][data-flx-message-id][data-flx-channel-id]:not([data-flx-guild-id])';
  const numeric = id => /^\d{1,20}$/.test(id);
  const channel = () => (location.pathname + location.hash).match(/\/channels\/@me\/(\d+)(?:\/|$|#)/)?.[1];
  function element(tag, text, style) {
    const node = document.createElement(tag);
    if (text) node.textContent = text;
    if (style) node.style.cssText = style;
    return node;
  }
  function button(label, action) {
    const b = element('button', label, 'font:600 13px system-ui;color:#f5f6ff;background:#394056;padding:7px 12px;border:0;border-radius:7px;cursor:pointer;white-space:nowrap');
    b.type = 'button';
    b.onclick = action;
    return b;
  }

  let selected, dialog;
  const launch = button('Thread · Pins', () => openThread(selected));
  launch.title = 'Open direct replies and pinned messages';
  launch.style.cssText += ';position:fixed;z-index:1000;box-shadow:0 2px 9px #0005';
  const hide = () => { launch.remove(); selected = null; };
  function offer(event) {
    if (dialog || launch.contains(event.target)) return;
    const row = event.target.closest?.(selector);
    if (!row || row.dataset.flxChannelId !== channel() || !numeric(row.dataset.flxMessageId)) return hide();
    if (selected === row) return;
    selected = row;
    const box = row.getBoundingClientRect();
    launch.style.right = Math.max(12, innerWidth - box.right + 12) + 'px';
    launch.style.top = Math.max(6, Math.min(innerHeight - 40, box.bottom - 31)) + 'px';
    document.body.append(launch);
  }
  document.addEventListener('pointerover', offer);
  document.addEventListener('focusin', offer);
  document.addEventListener('scroll', hide, true);
  window.addEventListener('resize', hide);

  function openThread(row) {
    const dm = channel();
    if (!row?.isConnected || !dm || dm !== row.dataset.flxChannelId || dialog) return;
    const root = row.dataset.flxMessageId;
    const path = '/api/channels/' + dm;
    const endpoint = path + '/messages/' + root + '/thread';
    hide();
    const modal = element('dialog', '', 'margin:auto;width:min(510px,90vw);max-height:85vh;padding:20px;border:1px solid #49516a;border-radius:15px;color:#f3f5ff;background:#1b1e2b;box-shadow:0 20px 70px #0008;font:14px/1.45 system-ui');
    modal.setAttribute('aria-label','Direct message thread');
    dialog = modal;
    const header = element('div','','display:flex;align-items:center;gap:8px');
    const title = element('strong','Thread','flex:1;font-size:18px');
    const list = element('div','','overflow:auto;max-height:49vh;margin:12px 0;overscroll-behavior:contain');
    const status = element('div','','font-size:13px;color:#ffc4ad;white-space:pre-wrap');
    status.setAttribute('role','status');
    const input = element('textarea','','width:100%;box-sizing:border-box;resize:vertical;min-height:70px;padding:12px;background:#282d40;color:inherit;font:inherit;border:1px solid #515c78;border-radius:9px');
    input.maxLength = 4000;
    input.placeholder = 'Reply in this DM…';
    const footer = element('div','','display:flex;gap:8px;align-items:center;margin-top:8px');
    const info = element('span','Also visible in the conversation','flex:1;color:#b9c1d9;font-size:12px');
    const cancel = new AbortController();
    const alive = () => modal.open && dm === channel();
    const watch = setInterval(() => { if (!alive()) modal.close(); }, 400);
    modal.onclose = () => { clearInterval(watch); cancel.abort(); modal.remove(); dialog = null; };
    let busy = false, original, cursor, nonce, previous;
    async function api(url, method='GET', body) {
      if (!alive()) throw Error('Conversation changed.');
      const res = await fetch(url,{method,signal:cancel.signal,cache:'no-store',
        ...(body ? {headers:{'Content-Type':'application/json'},body:JSON.stringify(body)} : {})});
      const data = await res.json().catch(() => null);
      if (!alive()) throw Error('Conversation changed.');
      if (!res.ok) throw Error(data?.message || 'Operation failed. Check the connection and server version.');
      return data;
    }
    async function run(fn) {
      if (busy) return;
      busy = true;
      status.textContent = 'Working…';
      input.readOnly = true;
      try { await fn(); status.textContent = ''; }
      catch (e) { status.textContent = e.message; }
      finally { busy = false; input.readOnly = false; }
    }
    function render(m, first=false) {
      if (m?.channel_id !== dm || !numeric(m.id)) throw Error('Unexpected conversation.');
      const card = element('div','', 'padding:12px;border-radius:9px;margin:6px 0;white-space:pre-wrap;overflow-wrap:anywhere;background:' + (first?'#323b58':'#242939'));
      const time = new Date(m.timestamp);
      card.append(element('strong',m.author?.global_name || m.author?.username || 'Member'),
        element('span', Number.isNaN(+time)?'':'   '+time.toLocaleString(), 'color:#adb8d1;font-size:11px'),
        element('div',m.content || (m.attachments?.length?'[Attachment]':'[Message]'),'margin-top:5px'));
      return card;
    }
    const pin = button('Pin', () => run(async () => {
      if (!original) return;
      await api(path+'/pins/'+root, original.pinned?'DELETE':'PUT');
      await load();
    }));
    async function load(before) {
      const rows = await api(endpoint + (before ? '?before='+before : ''));
      if (!Array.isArray(rows)) throw Error('Thread unavailable.');
      const parent = rows.find(m => m.id === root);
      if (!parent || parent.channel_id !== dm) throw Error('Message unavailable.');
      const replies = rows.filter(m => m.id !== root).reverse();
      const cards = replies.map(m => render(m));
      if (!before) list.replaceChildren(render(parent,true));
      original = parent;
      pin.textContent = parent.pinned ? 'Unpin' : 'Pin';
      pin.hidden = false;
      input.hidden = footer.hidden = false;
      title.textContent = 'Thread';
      older.remove();
      list.firstChild.after(...cards);
      cursor = replies.length === 50 ? replies[0].id : null;
      if (cursor) list.firstChild.after(older);
      if (!before) list.scrollTop = list.scrollHeight;
    }
    const older = button('Older replies',()=>run(()=>load(cursor)));
    const pins = button('Pins',()=>run(async()=>{
      const data = await api(path+'/messages/pins');
      const cards = data.items.map(({message})=>render(message));
      title.textContent = 'Pinned messages';
      pin.hidden = input.hidden = footer.hidden = true;
      list.replaceChildren(...(cards.length ? cards : [element('p','No pinned messages yet.')]));
    }));
    const submit = button('Send reply',()=>run(async()=>{
      if (!original || !input.value.trim()) return;
      if (previous !== input.value) {
        nonce = Array.from(crypto.getRandomValues(new Uint32Array(4))).join('-');
        previous = input.value;
      }
      await api(path+'/messages','POST',{content:input.value,nonce,message_reference:{channel_id:dm,message_id:root}});
      input.value = '';
      previous = null;
      await load();
    }));
    submit.style.background = '#505cc5';
    input.onkeydown = e => { if (e.key==='Enter' && !e.shiftKey && !e.isComposing) { e.preventDefault(); submit.click(); } };
    header.append(title,button('Refresh thread',()=>run(()=>load())),pin,pins,button('Close',()=>modal.close()));
    footer.append(info,submit);
    pin.hidden = input.hidden = footer.hidden = true;
    modal.append(header,list,status,input,footer);
    document.body.append(modal);
    modal.showModal();
    run(()=>load());
  }
})();
