// Trace comparison, impulse controls and simulated audio devices.
const compareUI=(()=>{
 const angles=['#ffe2ef','#ffb9e2','#f290dc','#db82fa','#b099ff','#8d99ff','#678fff'];
 const threshold=.8;
 const lowCoherence=(u,m)=>quality(u,m)<threshold;
 // Allocate half the bar to the upper 20 dB, including the peak and clip zones.
 const meterPosition=db=>clamp(db<-20?(db+60)*1.25:100+db*2.5,0,100)+'%';
 const seats=['#f6c970','#85d49e','#fa8f9b'];
 const captures=['#91b6ff','#de91d5','#c6da73','#60bdac','#e9a079'];
 const stack=document.getElementById('frequencyStack');
 let second,readings=[],rampStart=null;
 const metersByName={};
 const legends=[];
 const compact=matchMedia('(max-height: 660px)');
 function foldHistory(folded=current===layouts[0]&&compact.matches){
  stack.classList.toggle('strip',folded);
  $('#foldHistory')?.setAttribute('aria-expanded',!folded);
 }
 function setupHistory(){
  $('#historybar').insertAdjacentHTML('beforeend','<button id="foldHistory" aria-label="Toggle spectrograph"></button>');
  $('#foldHistory').onclick=()=>foldHistory(!stack.classList.contains('strip'));
  compact.addEventListener('change',()=>{
   // Only the three-plot Compare stack needs to collapse on short screens.
   if(current===layouts[0])foldHistory();
   else if(layouts[0].state)delete layouts[0].state.folded;
  });
  foldHistory();
 }

 // Measure actual label widths so adding a trace never pushes out the plot controls.
 function fitLegend(el){
  const entries=[...el.querySelectorAll('.trace-key')],more=el.lastElementChild;
  if(!more)return;
  el.classList.remove('names-only');
  for(const entry of entries)entry.hidden=false;
  more.hidden=true;
  const available=el.clientWidth;
  const total=()=>entries.reduce((sum,e)=>sum+e.getBoundingClientRect().width,0);
  let used=total();
  if(used>available){
   el.classList.add('names-only');
   used=total();
  }
  let count=entries.length;
  if(used>available){
   more.hidden=false;
   do{
    const entry=entries[--count];
    used-=entry.getBoundingClientRect().width;
    more.textContent='+'+(entries.length-count)+' more';
    entry.hidden=true;
   }while(count&&used+more.offsetWidth>available);
   more.title=entries.slice(count).map(e=>e.firstChild.data).join('\n');
  }
 }
 function setupLegends(){
  const observer=new ResizeObserver(entries=>entries.forEach(({target})=>fitLegend(target)));
  for(const id of ['magnitude','phase']){
   const el=panels[id].querySelector('.trace-keys');
   legends.push(el);
   observer.observe(el);
  }
  document.fonts.addEventListener('loadingdone',()=>legends.forEach(fitLegend));
 }

 function chooseTrace(m,asB){
  if(asB&&m===selected&&!second){hint('Shift-click another measurement to set B');return}
  shown.add(m);
  if(asB){
   if(m===selected)selected=second;
   second=m;
  }else{
   if(m===second)second=selected;
   selected=m;
  }
  syncTree();
  paint();
 }
 function sourceDetails(){
  const pair=second?[selected,second]:[selected];
  function detail(label,value,shared=false){
   const cells=pair.map(value);
   const common=shared&&second&&cells[0]===cells[1];
   return '<tr><th scope="row">'+label+'</th>'+
    (common?'<td colspan="2">'+cells[0]+'</td>':cells.map(v=>'<td>'+v+'</td>').join(''))+'</tr>';
  }
  return `<table class="source-data" aria-label="Trace details">
   <thead><tr><th scope="col">Details</th>
    ${pair.map((m,i)=>'<th scope="col" style="--color:'+m.color+'" title="'+m.name+'">'+'AB'[i]+'</th>').join('')}
   </tr></thead>
   <tbody>
    ${detail('Coherence',(_,i)=>'<b id="coherence'+'AB'[i]+'"></b>')}
    ${detail('Capture',m=>m.source||'Live input')}
    ${detail('Arrival',m=>m.arrival.toFixed(2)+' ms')}
    ${detail('Ref delay',m=>m===live?'<span id="liveDelay"></span>':m.delay.toFixed(2)+' ms')}
    ${detail('In / Ref',m=>m.input+' / 4',true)}
    ${detail('Rate',()=>'48 kHz',true)}
   </tbody></table>`;
 }
 function syncTraces(){
  if(!shown.has(second)||second===selected)second=[...shown].find(m=>m!==selected);
  for(const [m,el] of files){
   const role=m===selected?'A':m===second?'B':'';
   const button=el.querySelector('.file');
   button.dataset.role=role;
   button.title=m.name+' · Click for A · Shift-click for B';
   button.setAttribute('aria-label',(role?role+' · ':'')+m.name);
  }
  const traces=[selected,...(second?[second]:[]),...[...shown].filter(m=>m!==selected&&m!==second)];
  $('#impulseKeys').innerHTML=traces.slice(0,2).map((m,i)=>
   '<span style="--color:'+m.color+'" title="'+m.name+'">'+'AB'[i]+'</span>').join('');
  const inspector=body('inspector');
  inspector.innerHTML=`
   <div class="group cursor-heading">Cursor <b id="freq"></b></div>
   <div class="compare-table">
    <div class="compare-row table-head"><span>Trace</span><span>dB</span><span>Phase °</span></div>
    <div class="trace-list"></div>
    ${second?'<div class="compare-row delta"><span>Δ B − A</span><b id="deltaGain"></b><b id="deltaPhase"></b></div>':''}
   </div>
   <div class="coherence-key"></div>
   ${sourceDetails()}`;
  for(const el of legends)el.replaceChildren();
  readings=traces.map((m,i)=>{
   const entry=document.createElement(i===0?'div':'button');
   entry.className='compare-row';
   entry.style.setProperty('--color',m.color);
   entry.innerHTML='<span class="trace-name"><i>'+(i<2?'AB'[i]:'')+'</i>'+m.name+'</span><b></b><b></b>';
   entry.title=i===0?'Reference A · '+m.name:'Compare '+m.name+' against A';
   if(i>0)entry.onclick=()=>chooseTrace(m,i>1);
   if(i===1)entry.title='Swap A and B';
   inspector.querySelector('.trace-list').append(entry);
   const fields=legends.map(el=>{
    const key=document.createElement('button');
    key.className='trace-key';
    key.style.setProperty('--color',m.color);
    key.title=m.name+' · Click for A · Shift-click for B';
    key.innerHTML=m.name+'<b></b>';
    key.onclick=e=>chooseTrace(m,e.shiftKey);
    el.append(key);
    return key.lastChild;
   });
   return {m,fields,entry,values:entry.querySelectorAll('b'),coherence:i<2?$('#coherence'+'AB'[i]):null};
  });
  for(const el of legends){
   const more=document.createElement('button');
   more.className='more-traces';
   more.onclick=()=>{
    $('.slot.max')?.classList.remove('max');
    if(panels.inspector.parentNode===spare){
     const target=panels.impulse.parentElement===spare?el.closest('.slot'):panels.impulse.parentElement;
     changeView(target,'inspector');
    }
    updateHeaders();
    activate(panels.inspector);
    inspector.scrollTop=0;inspector.querySelector('.trace-list').scrollTop=0;
   };
   el.append(more);
   fitLegend(el);
  }
  updateDelay();
 }
 function updateDelay(){
  const cell=$('#liveDelay');
  if(cell)cell.textContent=live.delay.toFixed(2)+' ms';
  $('#delayUnits').textContent=round(live.delay*48)+' smp · '+(live.delay*.343).toFixed(2)+' m';
  fitImpulse();
 }
 function readouts(){
  $('#freq').textContent=format(cursor);
  const available=hasData(cursor),key=$('.coherence-key');
  key.classList.toggle('no-data',!available);
  key.textContent=available?'Low coherence < '+threshold*100+'%':'No data above '+nyquistHz/1000+' kHz';
  for(const r of readings){
   const q=available?quality(cursor,r.m):null;
   r.low=available&&q<threshold;
   if(r.coherence){
    r.coherence.textContent=available?(100*q).toFixed(1)+'%':'—';
    r.coherence.classList.toggle('unreliable',r.low);
   }
   r.entry.classList.toggle('unreliable',r.low);
   for(const field of r.fields)field.parentElement.classList.toggle('unreliable',r.low);
   r.gain=available?magnitude(cursor,r.m):null;
   r.phase=available?phase(cursor,r.m):null;
   const gain=available?signed(r.gain,2):'—',angle=available?signed(r.phase,1):'—';
   r.fields[0].textContent=available?gain+' dB':'—';
   r.fields[1].textContent=available?angle+'°':'—';
   r.values[0].textContent=gain;
   r.values[1].textContent=angle;
  }
  if(second){
   const [a,b]=readings;
   $('.delta').classList.toggle('unreliable',a.low||b.low);
   $('#deltaGain').textContent=available?signed(b.gain-a.gain,2):'—';
   $('#deltaPhase').textContent=available?signed((b.phase-a.phase+540)%360-180,1):'—';
  }
 }
 // Window offsets are relative to A's reference, independently of display zoom.
 const offsets=[-.8,4],handles=[];
 const windowLength=()=>offsets[1]-offsets[0];
 function impulseView(){
  const relative=$('#duration').value==='ref';
  const duration=relative?9:parseInt($('#duration').value);
  const start=relative?-1.5:0;
  const ref=relative?0:selected.delay;
  const peak=m=>m.arrival-(relative?m.delay:0)-start;
  return {relative,duration,start,ref,peak,traces:second?[second,selected]:[selected]};
 }
 function fitImpulse(){
  const view=impulseView();
  if(view.traces.some(m=>view.peak(m)<0||view.peak(m)>=view.duration)){
   $('#duration').value=Math.max(...view.traces.map(m=>m.arrival))<12?'12 ms':'24 ms';
   hint('Impulse view extended to include the selected peaks');
  }
 }
 function setupImpulse(){
  const menu=$('#duration');
  $('#impulse .name').insertAdjacentHTML('afterend','<span id="impulseKeys"></span>');
  menu.add(new Option('Ref zoom','ref'),0);
  menu.value='ref';
  menu.title='Ref zoom aligns A and B to their own reference delays. Fixed durations show absolute time.';
  menu.onchange=()=>{fitImpulse();paint()};
  const surface=$('#impulse .surface');
  for(const [i,name] of ['start','end'].entries()){
   const handle=document.createElement('button');
   handle.className='window-edge';
   handle.setAttribute('role','slider');
   handle.setAttribute('aria-label','Window '+name+' relative to A');
   handle.title='Drag window '+name+' · Double-click to reset';
   function move(offset){
    const min=+handle.getAttribute('aria-valuemin'),max=+handle.getAttribute('aria-valuemax');
    offsets[i]=clamp(round(offset*100)/100,min,max);
    draw('impulse');
   }
   handle.onpointerdown=e=>{
    handle.setPointerCapture(e.pointerId);
    const view=impulseView(),rect=surface.getBoundingClientRect();
    handle.onpointermove=ev=>move(view.start-view.ref+(ev.clientX-rect.left)*view.duration/rect.width);
   };
   handle.onlostpointercapture=()=>{handle.onpointermove=null};
   handle.onkeydown=e=>{
    if(!['ArrowLeft','ArrowRight'].includes(e.key))return;
    e.preventDefault();
    move(offsets[i]+(e.key==='ArrowRight' ? .05 : -.05));
   };
   handle.ondblclick=()=>move(i===0?-.8:4);
   surface.append(handle);handles.push(handle);
  }
  body('impulse').insertAdjacentHTML('beforeend',`
   <div class="window-readout"><span id="windowRange"></span><span id="windowLabel"></span></div>`);
 }
 function drawWindow(c,w,h,view){
  const {start,duration,ref}=view;
  const x=t=>(t-start)/duration*w;
  const left=x(ref+offsets[0]),right=x(ref+offsets[1]);
  c.save();
  c.fillStyle='#87b7df12';
  c.fillRect(left,20,right-left,h-20);
  handles.forEach((handle,i)=>{
   const min=i?offsets[0]+.25:Math.min(start-ref,offsets[0]);
   const max=i?Math.max(start+duration-ref,offsets[1]):offsets[1]-.25;
   handle.style.left=clamp(i?right:left,6,w-6)+'px';
   handle.setAttribute('aria-valuemin',min);
   handle.setAttribute('aria-valuemax',max);
   handle.setAttribute('aria-valuenow',offsets[i]);
   handle.setAttribute('aria-valuetext',signed(offsets[i],2)+' ms');
  });
  c.lineWidth=1;
  c.setLineDash([3,3]);c.strokeStyle='#f4ce81';
  c.beginPath();c.moveTo(x(ref),20);c.lineTo(x(ref),h);c.stroke();
  c.restore();
  const reference='Ref '+selected.delay.toFixed(2)+' ms';
  $('#windowLabel').textContent=reference;
  $('#windowRange').textContent='Window '+signed(offsets[0],2)+' → '+signed(offsets[1],2)+' ms ('+windowLength().toFixed(2)+')';
  $('#windowRange').title='A · '+reference+' · Drag either edge to adjust the Impulse window. Magnitude and Phase remain ungated.';
 }

 function setupDelay(){
  const field=$('#delay'),control=field.parentElement;
  field.title='Drag sideways to adjust · Click to type';
  field.onkeydown=e=>{
   if(e.key==='Escape'){
    e.stopPropagation();
    field.value=live.delay.toFixed(2);
    field.blur();
   }else if(e.key==='Enter')field.blur();
  };
  let drag=null;
  control.onpointerdown=e=>{
   if(e.button!==0||!e.isPrimary)return;
   if(e.target===field&&document.activeElement===field)return;
   if(e.target===field)e.preventDefault();
   if(document.activeElement===field)field.blur();
   drag={id:e.pointerId,x:e.clientX,value:live.delay,moved:false};
   e.target.setPointerCapture(e.pointerId);
  };
  control.onpointermove=e=>{
   if(drag?.id!==e.pointerId)return;
   const dx=e.clientX-drag.x;
   if(!drag.moved){
    if(Math.abs(dx)<3)return;
    drag.moved=true;
    // Release on the group so a drag from a button doesn't also click it.
    control.setPointerCapture(e.pointerId);
    control.classList.add('dragging');
   }
   setDelay(drag.value+round(dx)*Number(field.step),updateDelay);
  };
  control.onpointerup=control.onpointercancel=e=>{
   if(drag?.id!==e.pointerId)return;
   if(e.type==='pointercancel')setDelay(drag.value,updateDelay);
   else if(!drag.moved&&e.target===field){
    field.focus();
    field.select();
   }
   control.classList.remove('dragging');
   drag=null;
  };
 }
 function setupTransfer(){
  $('#coh').title='Overlay coherence for trace A · Dashed segments indicate coherence below '+threshold*100+'%';
  setupDelay();
  for(const name of ['mic','ref']){
   const bar=$('#'+name+'Meter');
   bar.innerHTML='<i class="peak-hold"></i>';
   const clip=document.createElement('button');
   clip.className='clip';clip.textContent='Clip';
   clip.title='Clear held clip indicator';
   clip.setAttribute('aria-label','Reset '+name+' clip indicator');
   clip.onclick=()=>clip.classList.remove('clipped');
   bar.previousElementSibling.append(clip);
   metersByName[name]={bar,clip,peak:-60,until:0};
  }
  $('#transfer').style.setProperty('--meter-warning',meterPosition(-6));
  $('#transfer').style.setProperty('--meter-clip',meterPosition(-1.5));
  $('#refMeter').insertAdjacentHTML('afterend','<div class="meter-scale">'+[-60,-40,-20,-12,-6,0].map(db=>'<span style="left:'+meterPosition(db)+'">'+db+'</span>').join('')+'</div>');
  setupImpulse();
 }
 function setupLive(){
  const toggle=$('#noise');
  toggle.onclick=()=>{
   generated=!generated;
   rampStart=generated?performance.now():null;
   if(!generated)for(const state of Object.values(metersByName))state.peak=-60;
   transport();
  };
 }
 function updateTransport(){
  $('#noise').setAttribute('aria-checked',generated);
  $('#switch-state').textContent=generated?'On':'Off';
 }
 function meters(level){
  const now=performance.now();
  const fraction=rampStart===null?1:clamp((now-rampStart)/1000,0,1);
  $('#rampState').textContent=fraction<1?'Fade in · '+round(100*fraction)+'%':'Fade in · 1 s';
  if(fraction===1)rampStart=null;
  const gain=generated?level+20*Math.log10(Math.max(.001,fraction)):-100;
  for(const [name,db] of [['mic',gain-2+2*sin(4*live.t)],['ref',gain+1.5+sin(5*live.t)+4.5*Math.max(0,sin(live.t*2))**16]]){
   const state=metersByName[name];
   if(db>=state.peak||now>=state.until){state.peak=db;state.until=now+1500}
   state.bar.style.setProperty('--peak',meterPosition(db));
   state.bar.style.setProperty('--hold',meterPosition(state.peak));
   if(db>=0)state.clip.classList.add('clipped');
   $('#'+name+'DB').textContent=generated?signed(db)+' dBFS':'−∞ dBFS';
  }
 }
 function setupDevice(){
  const chip=$('header .device');
  const dialog=document.createElement('dialog');
  dialog.id='deviceStatus';dialog.setAttribute('aria-labelledby','deviceTitle');
  dialog.innerHTML=`
   <form method="dialog"><strong id="deviceTitle">Scarlett 4i4</strong><button aria-label="Close">×</button></form>
   <div class="info">${row('Project rate','48 kHz')}${row('Device rate','<b id="deviceRate"></b>')}
   ${row('Buffer','128 samples')}${row('Round trip','<b id="latency"></b>')}${row('Dropouts','<b id="dropouts"></b>')}</div>
   <p role="status"></p>
   <label>Simulated status<select><option>Connected</option><option>Rate mismatch</option><option>Dropouts</option></select></label>`;
  document.body.append(dialog);
  chip.onclick=()=>dialog.showModal();
  const status=dialog.querySelector('select');
  status.onchange=()=>{
   const state=status.selectedIndex;
   const rate=state===1?'44.1 kHz':'48 kHz';
   $('#deviceRate').textContent=rate;
   $('#latency').textContent=state===2?'17.6 ms':'7.4 ms';
   $('#dropouts').textContent=state===2?'3 in 60 s':'0 in 60 s';
   chip.querySelector('span').textContent=[rate,'Rate mismatch','3 dropouts'][state];
   chip.classList.toggle('fault',!!state);
   dialog.querySelector('p').textContent=['Device and project rates match.','The device rate differs from the project rate.','Three audio buffers were lost in the last minute.'][state];
  };
  status.onchange();
 }
 function setup(){
  setupLegends();
  setupHistory();
  setupTransfer();
  setupLive();
  setupDevice();
 }
 return {angles,seats,captures,setup,syncTraces,chooseTrace,readouts,lowCoherence,impulseView,drawWindow,meters,transport:updateTransport,foldHistory,
  get ramping(){return rampStart!==null}};
})();
