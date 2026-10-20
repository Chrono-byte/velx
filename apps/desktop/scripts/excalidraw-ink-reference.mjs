import { pathToFileURL } from 'node:url';
import { resolve } from 'node:path';
const { getStroke } = await import(pathToFileURL(resolve(process.argv[2])).href);
const { LaserPointer } = await import(pathToFileURL(resolve(process.argv[3])).href);
import { writeFileSync } from 'node:fs';
const traces = {
 dot: [[0,0,.5]],
 short: [[0,0,.2],[4,2,.8]],
 release: [[0,0,.5],[2,0,.5],[4,1,.5],[8,0,.5],[16,2,.5],[32,0,.5],[64,10,.5],[112,30,.5],[160,35,.5],[208,32,.5],[250,0,.5],[250,0,0]],
 corners: [[0,0,.1],[20,0,.2],[40,0,.3],[40,20,.4],[20,20,.5],[20,-10,.6],[40,-10,.7],[20,-10,.8],[0,10,1]],
 jitter: Array.from({length:50},(_,i)=>[i*2,i%2?1:-1,.5]),
 pressure: Array.from({length:20},(_,i)=>[i*5,Math.sin(i/3)*10,i/19]),
};
const cases=[];
for (const [name,input] of Object.entries(traces)) for(const width of [2.8,11.2]) for (const precise of [false,true]) for(const pressure of [false,true]) {
 const strokeWidth=width/2.8;
 const streamline=precise?.2:.5;
 let outline;
 if(pressure) outline=getStroke(input.map(p=>precise?p:p.slice(0,2)),{size:strokeWidth*4.25, thinning:.6,smoothing:.5,streamline,easing:t=>Math.sin(t*Math.PI/2),simulatePressure:!precise,last:true});
 else { const laser=new LaserPointer({size:strokeWidth*1.4,streamline,simplify:0,sizeMapping:({pressure})=>Math.max(.1,pressure)}); input.forEach(([x,y])=>laser.addPoint([x,y,1])); outline=laser.getStrokeOutline().map(([x,y])=>[x,y]); }
 cases.push({name:`${name}-${width}-${precise?'precise':'mouse'}-${pressure?'pressure':'constant'}`,width,precise,pressure,input,outline});
}
writeFileSync(new URL('../tests/fixtures/excalidraw-ink.json', import.meta.url),JSON.stringify({source:'Excalidraw shape.ts, perfect-freehand 1.2.0, @excalidraw/laser-pointer 1.3.1',cases}));
console.log(cases.length+' reference strokes');
