// Pure transition policy. Reachability from another device is deliberately not inferred.
export function networkChange(running:boolean,previous:{address:string;networkId:string}|undefined,available:readonly {address:string;networkId:string;private:boolean}[],activeTransfers:boolean,listenAddress=previous?.address):'keep'|'wait'|'stop'{
  if(!running||!previous||listenAddress!==previous.address||available.some(n=>n.private&&n.address===previous.address&&n.networkId===previous.networkId))return 'keep';
  return activeTransfers?'wait':'stop';
}
