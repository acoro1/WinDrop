import { terminalPhases, type TransferView } from './ui';
const uploadPhases = ['pending', 'ready', 'receiving', 'verifying'];

export function mergeTransfer<T extends TransferView>(current: T | undefined, next: T): T {
  if (!current) return next;
  if (terminalPhases.has(current.phase)) return current;
  if (terminalPhases.has(next.phase)) return next;
  if (current.direction === 'incoming' && uploadPhases.indexOf(current.phase) > uploadPhases.indexOf(next.phase)
      && uploadPhases.includes(next.phase)) return current;
  return next.done < current.done ? {...next, done: current.done} : next;
}

export function batchProgress(files: TransferView[]) {
  const total=files.reduce((n,f)=>n+f.size,0), done=files.reduce((n,f)=>n+Math.min(f.done,f.size),0);
  const completed=files.filter(f=>f.phase==='completed').length;
  const failed=files.filter(f=>['failed','rejected','expired','cancelled'].includes(f.phase)).length;
  const pending=files.filter(f=>!terminalPhases.has(f.phase)).length;
  return {total,done,completed,failed,pending,finished:files.length>0&&pending===0,percent:total?Math.min(100,done/total*100):files.length&&!pending?100:0};
}
export class BatchQueue {
  private active=0;
  private waiting:(()=>void)[]=[];
  constructor(private limit:()=>number) {}
  run<T>(task:()=>Promise<T>):Promise<T> {
    return new Promise<T>((resolve,reject)=>{this.waiting.push(()=>{this.active++;void Promise.resolve().then(task).then(resolve,reject).finally(()=>{this.active--;this.pump();});});this.pump();});
  }
  private pump(){while(this.active<Math.max(1,Math.min(4,this.limit()))&&this.waiting.length)this.waiting.shift()!();}
}
