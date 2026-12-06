import { useEffect, useRef, useState } from "react";
import * as THREE from "three";
import { OrbitControls } from "three/examples/jsm/controls/OrbitControls.js";
import { IfcAPI, IFCBEAM, IFCCOLUMN, IFCDOOR, IFCFOOTING, IFCMEMBER, IFCPLATE, IFCROOF, IFCSLAB, IFCSTAIR, IFCWALL, IFCWALLSTANDARDCASE, IFCWINDOW } from "web-ifc";
import { useT } from "../i18n";

/** Màu mặc định theo loại cấu kiện khi file IFC không gán màu. */
const TYPE_COLORS: Record<number, [number, number, number, number]> = {
  [IFCCOLUMN]: [0.18, 0.64, 0.87, 1],
  [IFCBEAM]: [0.17, 0.16, 0.51, 1],
  [IFCMEMBER]: [0.17, 0.16, 0.51, 1],
  [IFCSLAB]: [0.72, 0.74, 0.78, 1],
  [IFCFOOTING]: [0.55, 0.5, 0.45, 1],
  [IFCWALL]: [0.93, 0.91, 0.86, 1],
  [IFCWALLSTANDARDCASE]: [0.93, 0.91, 0.86, 1],
  [IFCPLATE]: [0.6, 0.65, 0.7, 1],
  [IFCROOF]: [0.84, 0.15, 0.17, 1],
  [IFCSTAIR]: [0.96, 0.66, 0.11, 1],
  [IFCWINDOW]: [0.6, 0.8, 0.95, 0.4],
  [IFCDOOR]: [0.6, 0.45, 0.3, 1],
};

export type Picked = { expressID: number; guid: string; type: string; name: string };

/** Trình xem IFC 3D: tải file, dựng lưới bằng web-ifc, hiển thị bằng three.js; bấm để chọn cấu kiện. */
export default function IfcViewer({ url, onIssue }: { url: string; onIssue?: (p: Picked) => void }) {
  const { t } = useT();
  const host = useRef<HTMLDivElement>(null);
  const [status, setStatus] = useState(t("viewer.loading"));
  const [picked, setPicked] = useState<Picked | null>(null);

  useEffect(() => {
    const el = host.current!;
    let disposed = false;
    const renderer = new THREE.WebGLRenderer({ antialias: true });
    renderer.setPixelRatio(window.devicePixelRatio);
    renderer.setSize(el.clientWidth, el.clientHeight);
    renderer.setClearColor(0xf5f6fa);
    el.appendChild(renderer.domElement);
    const scene = new THREE.Scene();
    const camera = new THREE.PerspectiveCamera(50, el.clientWidth / el.clientHeight, 0.1, 5000);
    camera.position.set(30, 30, 30);
    scene.add(new THREE.HemisphereLight(0xffffff, 0x888888, 2.2));
    const sun = new THREE.DirectionalLight(0xffffff, 1.2);
    sun.position.set(50, 100, 30);
    scene.add(sun);
    const controls = new OrbitControls(camera, renderer.domElement);
    const model = new THREE.Group();
    scene.add(model);
    const highlight = new THREE.MeshLambertMaterial({ color: 0xf4a81d, side: THREE.DoubleSide });
    let selected: { mesh: THREE.Mesh; mat: THREE.Material }[] = [];

    const materials = new Map<string, THREE.Material>();
    const ifc = new IfcAPI();
    let modelID = -1;
    let frame = 0;
    const loop = () => {
      frame = requestAnimationFrame(loop);
      controls.update();
      renderer.render(scene, camera);
    };
    loop();

    const resize = () => {
      camera.aspect = el.clientWidth / el.clientHeight;
      camera.updateProjectionMatrix();
      renderer.setSize(el.clientWidth, el.clientHeight);
    };
    window.addEventListener("resize", resize);

    (async () => {
      try {
        ifc.SetWasmPath("/wasm/", true);
        await ifc.Init(undefined, true);
        const res = await fetch(url);
        if (!res.ok) throw new Error(String(res.status));
        const data = new Uint8Array(await res.arrayBuffer());
        if (disposed) return;
        modelID = ifc.OpenModel(data);
        ifc.StreamAllMeshes(modelID, (mesh) => {
          const n = mesh.geometries.size();
          const typeColor = TYPE_COLORS[ifc.GetLineType(modelID, mesh.expressID)];
          for (let i = 0; i < n; i++) {
            const pg = mesh.geometries.get(i);
            if (pg.geomType !== undefined && pg.geomType !== 0) continue;
            const g = ifc.GetGeometry(modelID, pg.geometryExpressID);
            // Sao chép ra khỏi bộ nhớ WASM: vùng nhớ đó bị ghi đè ở lần gọi sau.
            const v = new Float32Array(ifc.GetVertexArray(g.GetVertexData(), g.GetVertexDataSize()));
            const idx = new Uint32Array(ifc.GetIndexArray(g.GetIndexData(), g.GetIndexDataSize()));
            const geom = new THREE.BufferGeometry();
            const inter = new THREE.InterleavedBuffer(v, 6);
            geom.setAttribute("position", new THREE.InterleavedBufferAttribute(inter, 3, 0));
            geom.setAttribute("normal", new THREE.InterleavedBufferAttribute(inter, 3, 3));
            geom.setIndex(new THREE.BufferAttribute(idx, 1));
            const c = !pg.hasColor && typeColor ? { x: typeColor[0], y: typeColor[1], z: typeColor[2], w: typeColor[3] } : pg.color;
            const key = `${c.x},${c.y},${c.z},${c.w}`;
            let mat = materials.get(key);
            if (!mat) {
              mat = new THREE.MeshLambertMaterial({
                color: new THREE.Color(c.x, c.y, c.z), transparent: c.w < 1, opacity: c.w, side: THREE.DoubleSide,
              });
              materials.set(key, mat);
            }
            const m = new THREE.Mesh(geom, mat);
            m.matrixAutoUpdate = false;
            m.matrix.fromArray(pg.flatTransformation);
            m.userData.expressID = mesh.expressID;
            model.add(m);
            g.delete();
          }
        });
        // Đặt camera bao trọn mô hình
        model.updateMatrixWorld(true);
        const box = new THREE.Box3().setFromObject(model);
        if (!box.isEmpty()) {
          const size = box.getSize(new THREE.Vector3()).length();
          const center = box.getCenter(new THREE.Vector3());
          controls.target.copy(center);
          camera.position.copy(center).add(new THREE.Vector3(size * 0.6, size * 0.5, size * 0.6));
          camera.near = size / 1000;
          camera.far = size * 20;
          camera.updateProjectionMatrix();
        }
        setStatus("");
      } catch {
        if (!disposed) setStatus(t("error.generic"));
      }
    })();

    // Bấm (không kéo) để chọn cấu kiện
    const ray = new THREE.Raycaster();
    let down = { x: 0, y: 0 };
    const onDown = (e: PointerEvent) => { down = { x: e.clientX, y: e.clientY }; };
    const onUp = (e: PointerEvent) => {
      if (Math.hypot(e.clientX - down.x, e.clientY - down.y) > 4 || modelID < 0) return;
      const r = renderer.domElement.getBoundingClientRect();
      ray.setFromCamera(new THREE.Vector2(((e.clientX - r.left) / r.width) * 2 - 1, -((e.clientY - r.top) / r.height) * 2 + 1), camera);
      const hit = ray.intersectObjects(model.children, false)[0];
      selected.forEach((s) => (s.mesh.material = s.mat));
      selected = [];
      if (!hit) { setPicked(null); return; }
      const id = hit.object.userData.expressID as number;
      model.children.forEach((o) => {
        const m = o as THREE.Mesh;
        if (m.userData.expressID === id) { selected.push({ mesh: m, mat: m.material as THREE.Material }); m.material = highlight; }
      });
      try {
        const line = ifc.GetLine(modelID, id);
        setPicked({
          expressID: id,
          guid: line?.GlobalId?.value ?? "",
          type: ifc.GetNameFromTypeCode(ifc.GetLineType(modelID, id)) ?? "",
          name: line?.Name?.value ?? "",
        });
      } catch {
        setPicked({ expressID: id, guid: "", type: "", name: "" });
      }
    };
    renderer.domElement.addEventListener("pointerdown", onDown);
    renderer.domElement.addEventListener("pointerup", onUp);

    return () => {
      disposed = true;
      cancelAnimationFrame(frame);
      window.removeEventListener("resize", resize);
      controls.dispose();
      materials.forEach((m) => m.dispose());
      highlight.dispose();
      model.traverse((o) => { if ((o as THREE.Mesh).geometry) (o as THREE.Mesh).geometry.dispose(); });
      renderer.dispose();
      el.removeChild(renderer.domElement);
      try { if (modelID >= 0) ifc.CloseModel(modelID); } catch { /* đã đóng */ }
    };
  }, [url]);

  return (
    <div className="ifc" ref={host}>
      {status && <div className="hint" style={{ top: 12, bottom: "auto" }}>{status}</div>}
      <div className="hint">{t("viewer.ifcHint")}</div>
      {picked && (
        <div className="card pick">
          <strong>{t("viewer.element")}</strong>
          <div>{picked.type} {picked.name && `· ${picked.name}`}</div>
          <div style={{ fontFamily: "monospace", fontSize: 12 }}>{picked.guid}</div>
          {onIssue && picked.guid && <button style={{ marginTop: 8 }} onClick={() => onIssue(picked)}>{t("viewer.issueHere")}</button>}
        </div>
      )}
    </div>
  );
}
