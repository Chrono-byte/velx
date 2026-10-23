// Run with Bun: bun apps/desktop/scripts/excalidraw-tools-reference.mjs /path/to/excalidraw
import { pathToFileURL } from 'node:url';
import { resolve } from 'node:path';
import { readFileSync, writeFileSync } from 'node:fs';
import { execFileSync } from 'node:child_process';
const root = resolve(process.argv[2]);
const revision = execFileSync('git', ['-C', root, 'rev-parse', 'HEAD'], { encoding: 'utf8' }).trim();
const { LaserPointer } = await import(pathToFileURL(resolve(root, 'packages/laser-pointer/src/state.ts')).href);
const easeOut = k => 1 - (1 - k) ** 4;
const traces = {
  dot: [[0, 0, 0]],
  short: [[0, 0, 0], [20, 5, 120]],
  corners: [[0, 0, 0], [40, 0, 90], [40, 40, 180], [0, 40, 270], [0, 0, 360]],
  repeated: [[0, 0, 0], [0, 0, 0], [20, 20, 150], [20, 20, 150], [40, 0, 300]],
  long: Array.from({ length: 75 }, (_, i) => [i * 5, Math.sin(i / 4) * 15, i * 10]),
};
const laser = [];
for (const [name, samples] of Object.entries(traces)) {
  for (const zoom of [0.5, 1, 2]) for (const now of [750, 900, 1200, 1800]) {
    const trail = new LaserPointer({
      simplify: 0, streamline: 0.4,
      sizeMapping: ({ pressure, currentIndex, totalLength }) => {
        const t = Math.max(0, 1 - (now - pressure) / 1000);
        const l = (50 - Math.min(50, totalLength - currentIndex)) / 50;
        return Math.min(easeOut(l), easeOut(t));
      },
    });
    for (const sample of samples) trail.addPoint(sample);
    trail.close();
    laser.push({ name: `${name}-${zoom}-${now}`, samples: samples.map(([x,y,t])=>[x,y,t/1000]), zoom, now: now/1000, outline: trail.getStrokeOutline(2/zoom).map(([x,y])=>[x,y]) });
  }
}
// Evaluate the exact dependency-free upstream function instead of restating it.
const source = readFileSync(resolve(root, 'packages/element/src/bounds.ts'), 'utf8');
const body = source.match(/export const getDiamondPoints = \(element: ExcalidrawElement\) => \{([\s\S]*?)\n\};/)[1];
const diamondPoints = new Function('element', body);
const diamonds = [[80,80],[81,39],[1,1],[0,0],[120.5,77.25]].map(([width,height]) => ({ width, height, points: diamondPoints({ width, height }) }));
writeFileSync(new URL('../src/tests/fixtures/excalidraw-tools.json', import.meta.url), JSON.stringify({revision, laser, diamonds}));
console.log(`${laser.length} laser cases, ${diamonds.length} diamond cases at ${revision}`);

const mathRoot = resolve(root, 'packages/math/src');
const pca = await import(pathToFileURL(resolve(mathRoot, 'pca.ts')).href);
const poly = await import(pathToFileURL(resolve(mathRoot, 'polygon.ts')).href);
const segment = await import(pathToFileURL(resolve(mathRoot, 'segment.ts')).href);
const point = await import(pathToFileURL(resolve(mathRoot, 'point.ts')).href);
const recognizeSource = readFileSync(resolve(root, 'packages/element/src/convertToShape.ts'), 'utf8');
const snippet = recognizeSource.slice(recognizeSource.indexOf('const RESAMPLE_N'), recognizeSource.indexOf('// Converts a freedraw element'));
const js = new Bun.Transpiler({loader:'ts'}).transformSync(snippet).replace('export const recognizeShape', 'const recognizeShape');
const getBoundsFromPoints = points => points.reduce(([a,b,c,d],[x,y])=>[Math.min(a,x),Math.min(b,y),Math.max(c,x),Math.max(d,y)], [Infinity,Infinity,-Infinity,-Infinity]);
const recognizeShape = new Function('getBoundsFromPoints','convexHull','distanceToLineSegment','elongation','kurtosis','lineSegment','orientPrincipalAxes','pointFrom','polygonArea','principalAxes','principalCoords','skewness', `${js}\nreturn recognizeShape;`)(getBoundsFromPoints,poly.convexHull,segment.distanceToLineSegment,pca.elongation,pca.kurtosis,segment.lineSegment,pca.orientPrincipalAxes,point.pointFrom,poly.polygonArea,pca.principalAxes,pca.principalCoords,pca.skewness);
const recognition = [];
const shapes = {
  rectangle: [[0,0],[120,0],[120,80],[0,80],[0,0]],
  diamond: [[60,0],[120,40],[60,80],[0,40],[60,0]],
  ellipse: Array.from({length:65},(_,i)=>[60+60*Math.cos(i*Math.PI/32),40+40*Math.sin(i*Math.PI/32)]),
  line: Array.from({length:25},(_,i)=>[i*5,Math.sin(i)*2]),
  arrow: [[0,0],[20,0],[40,0],[80,0],[120,0],[100,-15],[120,0],[100,15]],
  elbow: [[0,0],[120,0],[120,120]],
  scribble: [[0,0],[30,80],[15,-40],[120,70],[90,0]],
  tap: [[0,0],[1,1],[2,2]],
};
for (const [name, points] of Object.entries(shapes)) for(const zoom of [0.1,1,2]) {
  const result = recognizeShape(points,null,zoom);
  recognition.push({name:`${name}-${zoom}`,points,zoom,tool:result.type});
}
const rough = [];
if (process.argv[3]) {
  const { RoughGenerator } = await import(pathToFileURL(resolve(process.argv[3], 'node_modules/roughjs/bin/generator.js')).href);
  const generator = new RoughGenerator();
  for (const tool of ['rectangle','diamond','ellipse','line']) for (const fillStyle of ['solid','hachure','cross-hatch','zigzag']) for (const roughness of [1,2]) {
    const width=120,height=80,strokeWidth=2,seed=42;
    const options={seed,strokeWidth,fillWeight:strokeWidth/2,hachureGap:strokeWidth*4,roughness,stroke:'#000000',preserveVertices:roughness<2,fillStyle,fill:'#000000',...(tool==='ellipse'?{curveFitting:1}:{})};
    const points=[[0,0],[width,0],[width,height],[0,height],[0,0]];
    const drawable=tool==='rectangle'?generator.rectangle(0,0,width,height,options):tool==='ellipse'?generator.ellipse(width/2,height/2,width,height,options):tool==='diamond'?generator.polygon([[61,0],[120,41],[61,80],[0,41]],options):generator.polygon(points,options);
    rough.push({name:`${tool}-${fillStyle}-${roughness}`,tool,width,height,strokeWidth,seed,roughness,fillStyle,sets:drawable.sets});
  }
}
writeFileSync(new URL('../src/tests/fixtures/excalidraw-tools.json', import.meta.url), JSON.stringify({revision,laser,diamonds,recognition,rough}));
console.log(`${recognition.length} recognition cases, ${rough.length} seeded rough.js 4.6.4 cases`);
