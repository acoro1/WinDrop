import english from './en.json';
export type Language='auto'|'es'|'en';
const catalog:Record<string,string>=english;
export function readLanguage(storage:Pick<Storage,'getItem'>):Language{try{const s=storage.getItem('windrop.language');return s==='es'||s==='en'?s:'auto';}catch{return 'auto';}}
let preference:Language=typeof localStorage==='undefined'?'auto':readLanguage(localStorage);
export function resolveLanguage(value:Language,languages:readonly string[]):'es'|'en'{return value==='auto'?(languages[0]?.toLowerCase().startsWith('es')?'es':'en'):value;}
export function locale(){return resolveLanguage(preference,typeof navigator==='undefined'?['es']:navigator.languages);}
export function t(key:string,...values:unknown[]){const text=locale()==='en'?(catalog[key]??key):key;return text.replace(/\{(\d+)\}/g,(_,index)=>String(values[Number(index)]??''));}
export function tr(parts:TemplateStringsArray,...values:unknown[]){return t(parts.reduce((key,part,index)=>key+(index?`{${index-1}}`:'')+part,''),...values);}
export function errorMessage(error:unknown){const key=messageKey(String(error).replace(/^Error:\s*/,''));return key?t(key):t('No se pudo completar. Revisa la carpeta, el espacio libre y la conexión.');}
export function messageKey(text:string){return catalog[text]?text:Object.keys(catalog).find(key=>catalog[key]===text);}
// Only called for authored UI markup. Never pass filenames, paths or server data here.
export function H(markup:string){
  const template=document.createElement('template');template.innerHTML=markup;
  const walker=document.createTreeWalker(template.content,NodeFilter.SHOW_TEXT);const nodes:Text[]=[];
  while(walker.nextNode())nodes.push(walker.currentNode as Text);
  for(const node of nodes){const key=node.data.trim();if(!catalog[key]||['STYLE','SCRIPT','PRE'].includes(node.parentElement?.tagName||''))continue;
    const parent=node.parentElement!;
    if(parent.childNodes.length===1){parent.dataset.i18n=key;node.data=node.data.replace(key,t(key));}
    else{const span=document.createElement('span');span.dataset.i18n=key;span.textContent=t(key);node.replaceWith(span);}
  }
  for(const node of template.content.querySelectorAll<HTMLElement>('*'))for(const attr of ['aria-label','title','placeholder']){const key=node.getAttribute(attr);if(key&&catalog[key]){node.setAttribute('data-i18n-'+attr,key);node.setAttribute(attr,t(key));}}
  return template.innerHTML;
}
function apply(){
  document.documentElement.lang=locale();
  for(const node of document.querySelectorAll<HTMLElement>('[data-i18n]'))node.textContent=t(node.dataset.i18n!);
  for(const attr of ['aria-label','title','placeholder'])for(const node of document.querySelectorAll<HTMLElement>('[data-i18n-'+attr+']'))node.setAttribute(attr,t(node.getAttribute('data-i18n-'+attr)!));
  for(const select of document.querySelectorAll<HTMLSelectElement>('[data-language]'))select.value=preference;
  document.getElementById('toast-stack')?.replaceChildren();
}
export function setLanguage(value:Language){preference=value;try{localStorage.setItem('windrop.language',value);}catch{}apply();window.dispatchEvent(new Event('windrop-language'));}
export function mountLanguage(select:HTMLSelectElement){select.dataset.language='true';select.innerHTML=H('<option value="auto">Automático</option><option value="es">Español</option><option value="en">English</option>');select.value=preference;select.onchange=()=>setLanguage(select.value as Language);apply();}
if(typeof window!=='undefined'){window.addEventListener('languagechange',()=>{if(preference==='auto'){apply();window.dispatchEvent(new Event('windrop-language'));}});}
