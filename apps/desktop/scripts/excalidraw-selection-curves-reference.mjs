import {readFileSync,writeFileSync} from 'node:fs';
import {resolve} from 'node:path';
import {pathToFileURL} from 'node:url';
const root=resolve(process.argv[2]),deps=resolve(process.argv[3]);
const math=await import(pathToFileURL(resolve(root,'packages/math/src/point.ts')).href);
const {pointsOnBezierCurves}=await import(pathToFileURL(resolve(deps,'node_modules/points-on-curve/lib/index.js')).href);
const source=readFileSync(resolve(root,'packages/utils/src/shape.ts'),'utf8');
const transpile=s=>new Bun.Transpiler({loader:'ts'}).transformSync(s).replace(/\bexport (?=const |function )/g,'');
const curve=source.slice(source.indexOf('export const getCurveShape'),source.indexOf('const polylineFromPoints'));
const getCurveShape=new Function('pointFrom','pointFromArray','pointRotateRads','curve','getCurvePathOps','invariant',`${transpile(curve)};return getCurveShape;`)(math.pointFrom,math.pointFromArray,math.pointRotateRads,(...p)=>p,shape=>shape.sets.find(s=>s.type==='path').ops,(v,m)=>{if(!v)throw new Error(m)});
const reference=JSON.parse(readFileSync(new URL('../src/tests/fixtures/excalidraw-arrowheads.json',import.meta.url)));
const cases=[];
for(const c of reference.cases.filter(c=>c.head==='arrow'&&c.start)) for(const angle of [0,Math.fround(.6)]) {
 const xs=c.points.map(p=>p[0]),ys=c.points.map(p=>p[1]);
 const center=[(Math.min(...xs)+Math.max(...xs))/2,(Math.min(...ys)+Math.max(...ys))/2];
 const shape=getCurveShape({sets:c.body},[0,0],angle,center);
 cases.push({...c,tool:"Arrow",fill:false,angle,outlines:shape.data.map(curve=>pointsOnBezierCurves(curve,10))});
}
const {RoughGenerator}=await import(pathToFileURL(resolve(deps,'node_modules/roughjs/bin/generator.js')).href);
const shapeSource=readFileSync(resolve(root,'packages/element/src/shape.ts'),'utf8');
const optionsSource=shapeSource.slice(shapeSource.indexOf('const getDashArrayDashed'),shapeSource.indexOf('const modifyIframeLikeForRoughOptions'));
const utilsSource=readFileSync(resolve(root,'packages/element/src/utils.ts'),'utf8');
const loopSource=utilsSource.slice(utilsSource.indexOf('export const isPathALoop'),utilsSource.indexOf('export const getCornerRadius'));
const isPathALoop=new Function('pointDistance','LINE_CONFIRM_THRESHOLD',`${transpile(loopSource)};return isPathALoop;`)(math.pointDistance,8);
const generateRoughOptions=new Function('ROUGHNESS','applyDarkModeFilter','isTransparent','isLinearElement','canChangeRoundness','isPathALoop',`${transpile(optionsSource)};return generateRoughOptions;`)({cartoonist:2},c=>c,c=>c==='transparent',e=>e.type==='arrow'||e.type==='line',t=>t==='arrow'||t==='line',isPathALoop);
const closedSource=source.slice(source.indexOf('export const getClosedCurveShape'),source.indexOf('/**',source.indexOf('export const getClosedCurveShape')));
const polygon=await import(pathToFileURL(resolve(root,'packages/math/src/polygon.ts')).href);
const getClosedCurveShape=new Function('pointFrom','pointRotateRads','polygonFromPoints','getCurvePathOps','pointsOnBezierCurves',`${transpile(closedSource)};return getClosedCurveShape;`)(math.pointFrom,math.pointRotateRads,polygon.polygonFromPoints,shape=>shape.sets.find(s=>s.type==='path').ops,pointsOnBezierCurves);
for(const points of [[[0,0],[120,0],[60,80],[0,0]],[[0,0],[120,0],[60,80],[6,4]],[[0,0],[120,0],[60,80],[9,0]]])
for(const roughness of [0,1,2]) for(const strokeStyle of ['solid','dashed','dotted']) for(const rounded of [false,true]) for(const angle of [0,Math.fround(.6)]) {
 const width=[.5,2,8][roughness],seed=42;
 const center=[60,40];
 const element={type:'line',points,seed,roughness,strokeWidth:width,strokeColor:'#000000',strokeStyle,backgroundColor:'#ff0000',fillStyle:'solid',width:120,height:80,roundness:rounded?{type:2}:null};
 const options=generateRoughOptions(element);
 const generator=new RoughGenerator();
 const body=rounded?generator.curve(points,options):options.fill?generator.polygon(points,options):generator.linearPath(points,options);
 const closed=Math.hypot(points.at(-1)[0],points.at(-1)[1])<=8;
 const shape=closed?getClosedCurveShape(element,body,[0,0],angle,center):getCurveShape(body,[0,0],angle,center);
 cases.push({name:`filled-${points.at(-1)}-${roughness}-${strokeStyle}-${rounded}-${angle}`,tool:'Line',fill:true,points,width,seed,roughness,strokeStyle,rounded,angle,outlines:shape.type==='polygon'?[shape.data]:shape.data.map(c=>pointsOnBezierCurves(c,10))});
}
writeFileSync(new URL('../src/tests/fixtures/excalidraw-selection-curves.json',import.meta.url),JSON.stringify({revision:reference.revision,cases}));
console.log(`${cases.length} selection curve cases`);
