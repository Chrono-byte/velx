// Bun: use the pinned upstream's winding, enclosure and clipping functions.
import {readFileSync,writeFileSync} from 'node:fs';
import {resolve} from 'node:path';
import {pathToFileURL} from 'node:url';
import {execFileSync} from 'node:child_process';
const root=resolve(process.argv[2]);
const polygon=await import(pathToFileURL(resolve(root,'packages/math/src/polygon.ts')).href);
const segment=await import(pathToFileURL(resolve(root,'packages/math/src/segment.ts')).href);
const source=readFileSync(resolve(root,'packages/excalidraw/lasso/utils.ts'),'utf8');
const transpile=s=>new Bun.Transpiler({loader:'ts'}).transformSync(s);
const enclosureSource=source.slice(source.indexOf('const enclosureTest'),source.indexOf('const intersectionTest'));
const enclosure=new Function('polygonIncludesPointNonZero','pointOnLineSegment','lineSegment','pointFrom',`${transpile(enclosureSource)};return enclosureTest;`)(polygon.polygonIncludesPointNonZero,segment.pointOnLineSegment,(a,b)=>[a,b],(x,y)=>[x,y]);
const shapes=[[[0,0],[10,0],[10,10],[0,10]],[[0,0],[4,0],[5,8],[6,0],[10,0],[10,10],[0,10]],[[0,0],[10,0],[10,10],[0,10],[0,0],[10,0],[10,10],[0,10]]];
const cases=[];
for(const shape of shapes) for(let y=-1;y<=11;y++) for(let x=-1;x<=11;x++) {
 const path=polygon.polygonFromPoints(shape),p=[x,y];
 cases.push({polygon:shape,point:p,inside:enclosure(path,[[p,p]],[x,y,x,y],'contain')});
}
writeFileSync(new URL('../src/tests/fixtures/excalidraw-lasso.json',import.meta.url),JSON.stringify({revision:execFileSync('git',['-C',root,'rev-parse','HEAD'],{encoding:'utf8'}).trim(),cases}));
console.log(`${cases.length} upstream lasso enclosure cases`);
