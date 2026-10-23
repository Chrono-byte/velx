// Bun: generate actual upstream rounded geometry, not a restatement of its paths.
import {readFileSync,writeFileSync} from 'node:fs';
import {resolve} from 'node:path';
import {pathToFileURL} from 'node:url';
import {execFileSync} from 'node:child_process';
const root=resolve(process.argv[2]),deps=resolve(process.argv[3]);
const revision=execFileSync('git',['-C',root,'rev-parse','HEAD'],{encoding:'utf8'}).trim();
const {RoughGenerator}=await import(pathToFileURL(resolve(deps,'node_modules/roughjs/bin/generator.js')).href);
const shape=readFileSync(resolve(root,'packages/element/src/shape.ts'),'utf8');
const utils=readFileSync(resolve(root,'packages/element/src/utils.ts'),'utf8');
const bounds=readFileSync(resolve(root,'packages/element/src/bounds.ts'),'utf8');
const js=s=>new Bun.Transpiler({loader:'ts'}).transformSync(s).replace(/\bexport (?=const |function )/g,'');
const radiusSource=utils.slice(utils.indexOf('export const getCornerRadius'),utils.indexOf('const getDiagonalsForBindableElement'));
const getCornerRadius=new Function('ROUNDNESS','DEFAULT_PROPORTIONAL_RADIUS','DEFAULT_ADAPTIVE_RADIUS',`${js(radiusSource)};return getCornerRadius;`)({LEGACY:1,PROPORTIONAL_RADIUS:2,ADAPTIVE_RADIUS:3},.25,32);
const diamondSource=bounds.match(/export const getDiamondPoints = \(element: ExcalidrawElement\) => \{([\s\S]*?)\n\};/)[1];
const getDiamondPoints=new Function('element',diamondSource);
const optionsSource=shape.slice(shape.indexOf('const getDashArrayDashed'),shape.indexOf('const modifyIframeLikeForRoughOptions'));
const generateRoughOptions=new Function('ROUGHNESS','applyDarkModeFilter','isTransparent','isLinearElement','canChangeRoundness',`${js(optionsSource)};return generateRoughOptions;`)({cartoonist:2},c=>c,c=>c==='transparent',e=>e.type==='line'||e.type==='arrow',()=>true);
const shapeSource=shape.slice(shape.indexOf('const _generateElementShape'),shape.indexOf('export const ELBOW_ARROW_CORNER_RADIUS'));
const generate=new Function('THEME','getCornerRadius','getDiamondPoints','generateRoughOptions','modifyIframeLikeForRoughOptions',`${js(shapeSource)};return _generateElementShape;`)({DARK:'dark'},getCornerRadius,getDiamondPoints,generateRoughOptions,e=>e);
const cases=[];
for(const type of ['rectangle','diamond']) for(const [width,height] of [[8,6],[40,24],[128,128],[256,150],[120.5,77.25]]) for(const roughness of [0,1,2]) for(const strokeStyle of ['solid','dashed','dotted']) for(const fillStyle of [null,'solid','hachure','cross-hatch','zigzag']) {
 const element={type,width,height,roughness,strokeStyle,fillStyle:fillStyle??'solid',backgroundColor:fillStyle?'#000000':'transparent',strokeColor:'#000000',strokeWidth:2,seed:42,roundness:{type:type==='rectangle'?3:2}};
 const drawable=generate(element,new RoughGenerator(),{theme:'light'});
 cases.push({name:`${type}-${width}-${height}-${roughness}-${strokeStyle}-${fillStyle}`,tool:type==='rectangle'?'Rectangle':'Diamond',width,height,roughness,strokeStyle,fillStyle:({solid:'Solid',hachure:'Hachure','cross-hatch':'CrossHatch',zigzag:'Zigzag'})[fillStyle]??null,sets:drawable.sets});
}
writeFileSync(new URL('../src/tests/fixtures/excalidraw-rounded.json',import.meta.url),JSON.stringify({revision,cases}));
console.log(`${cases.length} upstream rounded-shape cases`);
