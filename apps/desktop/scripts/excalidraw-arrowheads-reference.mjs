// Run with Bun, using the pinned upstream checkout and a roughjs@4.6.4 reference install.
import { pathToFileURL } from 'node:url';
import { resolve } from 'node:path';
import { readFileSync, writeFileSync } from 'node:fs';
import { execFileSync } from 'node:child_process';
const root = resolve(process.argv[2]);
const dependencies = resolve(process.argv[3]);
const revision = execFileSync('git', ['-C', root, 'rev-parse', 'HEAD'], { encoding:'utf8' }).trim();
const { RoughGenerator } = await import(pathToFileURL(resolve(dependencies, 'node_modules/roughjs/bin/generator.js')).href);
const point = await import(pathToFileURL(resolve(root, 'packages/math/src/point.ts')).href);
const vector = await import(pathToFileURL(resolve(root, 'packages/math/src/vector.ts')).href);
const angle = await import(pathToFileURL(resolve(root, 'packages/math/src/angle.ts')).href);
const utils = await import(pathToFileURL(resolve(root, 'packages/math/src/utils.ts')).href);
const boundsSource = readFileSync(resolve(root, 'packages/element/src/bounds.ts'),'utf8');
const shapeSource = readFileSync(resolve(root, 'packages/element/src/shape.ts'),'utf8');
const utilsSource = readFileSync(resolve(root, 'packages/utils/src/shape.ts'),'utf8');
const transpile = source => new Bun.Transpiler({loader:'ts'}).transformSync(source).replace(/\bexport (?=const |function )/g,'');
const curveSource = utilsSource.slice(utilsSource.indexOf('export const getCurvePathOps'),utilsSource.indexOf('// linear',utilsSource.indexOf('export const getCurvePathOps')));
const getCurvePathOps = new Function(`${transpile(curveSource)}\nreturn getCurvePathOps;`)();
const geometrySource = boundsSource.slice(boundsSource.indexOf('const CARDINALITY_MARKER_SIZE'),boundsSource.indexOf('// TODO reuse shape.ts'));
const geometry = new Function('clamp','pointDistance','pointFrom','pointFromArray','pointRotateRads','degreesToRadians','vectorDot','vectorFromPoint','getCurvePathOps','invariant','isElbowArrow','ELBOW_ARROW_CORNER_RADIUS',
  `${transpile(geometrySource)}\nreturn {getArrowheadPoints,getArrowheadSize,getArrowheadAngle,CARDINALITY_ONE_OR_MANY_BAR_OFFSET,CARDINALITY_INNER_BAR_OFFSET,CARDINALITY_ZERO_CIRCLE_OFFSET,CARDINALITY_ZERO_CIRCLE_SCALE};`)(
  utils.clamp,point.pointDistance,point.pointFrom,point.pointFromArray,point.pointRotateRads,angle.degreesToRadians,vector.vectorDot,vector.vectorFromPoint,getCurvePathOps,
  (condition,message)=>{if(!condition)throw new Error(message);}, e=>!!e.elbowed,16);
const optionsSource = shapeSource.slice(shapeSource.indexOf('const getDashArrayDashed'),shapeSource.indexOf('const modifyIframeLikeForRoughOptions'));
const generateRoughOptions = new Function('ROUGHNESS','applyDarkModeFilter','isTransparent','isLinearElement','canChangeRoundness',`${transpile(optionsSource)}\nreturn generateRoughOptions;`)(
  {cartoonist:2}, color=>color, color=>color==='transparent', e=>e.type==='arrow'||e.type==='line', type=>type==='arrow'||type==='line');
const headsSource = shapeSource.slice(shapeSource.indexOf('const generateArrowheadCardinalityOne'),shapeSource.indexOf('/** The simplified centerline'));
const getArrowheadShapes = new Function('getArrowheadPoints','applyDarkModeFilter','getDashArrayDotted','CARDINALITY_ONE_OR_MANY_BAR_OFFSET','CARDINALITY_INNER_BAR_OFFSET','CARDINALITY_ZERO_CIRCLE_OFFSET','CARDINALITY_ZERO_CIRCLE_SCALE',`${transpile(headsSource)}\nreturn getArrowheadShapes;`)(
  geometry.getArrowheadPoints,color=>color,width=>[1.5,6+width],geometry.CARDINALITY_ONE_OR_MANY_BAR_OFFSET,geometry.CARDINALITY_INNER_BAR_OFFSET,geometry.CARDINALITY_ZERO_CIRCLE_OFFSET,geometry.CARDINALITY_ZERO_CIRCLE_SCALE);
const heads = ['arrow','bar','circle','circle_outline','triangle','triangle_outline','diamond','diamond_outline','cardinality_one','cardinality_many','cardinality_one_or_many','cardinality_exactly_one','cardinality_zero_or_one','cardinality_zero_or_many'];
const scenarios = [
  {name:'long',points:[[0,0],[120,40]],roughness:0,width:2,seed:42},
  {name:'short',points:[[0,0],[8,0]],roughness:1,width:1,seed:7},
  {name:'turn',points:[[0,0],[100,0],[100,6]],roughness:2,width:2,seed:93},
  {name:'acute',points:[[0,0],[90,0],[86,5]],roughness:1,width:8,seed:179},
  {name:'straight',points:[[0,0],[100,0],[106,0]],roughness:2,width:2,seed:111},
  {name:'backwards',points:[[0,0],[-120,40]],roughness:1,width:2,seed:53},
  {name:'round',points:[[0,0],[45,80],[100,60]],roughness:2,width:4,seed:78,rounded:true},
  {name:'round-short',points:[[0,0],[100,0],[103,3]],roughness:0,width:2,seed:211,rounded:true},
  {name:'fractional',points:[[0,0],[23.25,-4.5],[40.5,19.25]],roughness:1,width:0.5,seed:123},
  {name:'tiny',points:[[0,0],[1,0]],roughness:0,width:0.5,seed:348},
];
const generator = new RoughGenerator();
const cases = [];
for(const strokeStyle of ['solid','dashed','dotted']) for(const scenario of scenarios) for(const head of heads) for(const start of [true,false]) {
  const {points,roughness,width,seed,rounded=false} = scenario;
  const xs = points.map(p=>p[0]),ys=points.map(p=>p[1]);
  const element = {type:'arrow',points,seed,roughness,strokeWidth:width,strokeColor:'#000000',strokeStyle,backgroundColor:'transparent',width:Math.max(...xs)-Math.min(...xs),height:Math.max(...ys)-Math.min(...ys),roundness:rounded?{type:2}:null,startArrowhead:start?head:null,endArrowhead:start?null:head};
  const options=generateRoughOptions(element);
  const body=rounded?generator.curve(points,options):generator.linearPath(points,options);
  const shapes=getArrowheadShapes(element,[body],start?'start':'end',head,generator,options,'#ffffff',false);
  cases.push({strokeStyle,name:`${strokeStyle}-${scenario.name}-${head}-${start?'start':'end'}`,points,roughness,width,seed,rounded,head,start,body:body.sets,bodyWidth:body.options.strokeWidth,bodyDash:body.options.strokeLineDash??null,shapes:shapes.map(shape=>({backgroundFill:shape.options.fill==='#ffffff',width:shape.options.strokeWidth,dash:shape.options.strokeLineDash??null,sets:shape.sets}))});
}
writeFileSync(new URL('../src/tests/fixtures/excalidraw-arrowheads.json',import.meta.url),JSON.stringify({revision,cases}));
console.log(`${cases.length} arrowhead cases from ${revision}, roughjs@4.6.4`);
