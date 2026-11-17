import {connect} from './cdp.mjs';
import {writeFile} from 'node:fs/promises';
const c=await connect();let started=false;
try {
 const s=await c.invoke('direct_status');
 if(s.running||s.starting)throw Error('Existing server; leaving untouched');
 const before={running:s.running,settings:s.settings,interfaces:await c.invoke('direct_interfaces')};
 const address=process.env.WINDROP_LAN_IP||before.interfaces.find(i=>i.recommended)?.address;
 if(!address)throw Error('Set WINDROP_LAN_IP to the installed application LAN address for this historical baseline');
 const next=await c.invoke('direct_start',{address,port:29876,allowPlaintext:true});started=true;
 const http=await fetch(next.origin);const js=await fetch(next.origin+'/client.js');
 let localhost;try{localhost=(await fetch('http://127.0.0.1:29876',{signal:AbortSignal.timeout(2000)})).status;}catch{localhost='No loopback listener (interface-specific binding)';}
 const after=await c.invoke('direct_status');
 const report={version:'1.0.0-rc.1',before,origin:next.origin,listenAddress:next.listenAddress,qrMatchesOrigin:next.url.startsWith(next.origin+'/#'),http:http.status,htmlIncludesClient:(await http.text()).includes('/client.js'),js:js.status,jsBytes:(await js.text()).length,localhost,requestsReceived:after.requestsReceived,remoteRequestsReceived:after.remoteRequestsReceived,physicalSafari:false};
 await writeFile('artifacts/rc1-connection-baseline.json',JSON.stringify(report,null,2));console.log(JSON.stringify(report,null,2));
} finally {if(started)await c.invoke('direct_stop');c.close();}
