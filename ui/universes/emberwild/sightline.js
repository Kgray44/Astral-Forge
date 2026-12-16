import * as T from "three";

// Keep the original placement order across camera changes. Draw only a
// prefix of the existing GPU attributes. These six batches stay at the
// scene origin. Individual leaves move in the vertex shader.
function prepare(mesh) {
  const count = mesh.count;
  const geometry = mesh.geometry;
  geometry.computeBoundingBox();
  geometry.computeBoundingSphere();
  const local = geometry.boundingSphere.clone();
  // Bound both flex components in woodlandSurface.js at full gust and
  // flutter. Apply the padding before the nonuniform instance transform.
  const h = Math.max(0, geometry.boundingBox.max.y);
  const sway = h * (0.017 + 0.038) * Math.hypot(1 + 0.28 * h, 0.39 + 0.26 * h);
  local.radius += sway + 0.001;
  const matrix = new T.Matrix4();
  const sphere = new T.Sphere();
  const bounds = new Float32Array(count * 4);
  const matrices = mesh.instanceMatrix.array.slice();
  const colors = mesh.instanceColor.array.slice();
  const indices = new Uint32Array(count);
  const full = new T.Sphere();
  for (let i = 0; i < count; i++) {
    matrix.fromArray(matrices, i * 16);
    sphere.copy(local).applyMatrix4(matrix);
    sphere.center.toArray(bounds, i * 4);
    bounds[i * 4 + 3] = sphere.radius + 0.001;
    full.union(sphere);
    indices[i] = i;
  }
  // Never let Three derive the batch bound from a cropped first view.
  mesh.boundingSphere = full;
  const faces = (geometry.index?.count ?? geometry.attributes.position.count) / 3;
  const bytes =
    bounds.byteLength + matrices.byteLength + colors.byteLength + indices.byteLength;
  function select(frustum) {
    let kept = 0;
    let changed = false;
    for (let i = 0; i < count; i++) {
      sphere.center.fromArray(bounds, i * 4);
      sphere.radius = bounds[i * 4 + 3];
      if (!frustum.intersectsSphere(sphere)) continue;
      if (indices[kept] !== i) {
        indices[kept] = i;
        for (let j = 0; j < 16; j++)
          mesh.instanceMatrix.array[kept * 16 + j] = matrices[i * 16 + j];
        for (let j = 0; j < 3; j++)
          mesh.instanceColor.array[kept * 3 + j] = colors[i * 3 + j];
        changed = true;
      }
      kept++;
    }
    if (changed) {
      mesh.instanceMatrix.needsUpdate = true;
      mesh.instanceColor.needsUpdate = true;
    }
    mesh.count = kept;
    return (count - kept) * faces;
  }
  return { bytes, select };
}

export function sightline(meshes) {
  const batches = meshes
    .filter(
      (mesh) =>
        mesh.isInstancedMesh && mesh.count && mesh.instanceColor && !mesh.castShadow,
    )
    .map(prepare);
  const clip = new T.Matrix4();
  const last = new T.Matrix4();
  const frustum = new T.Frustum();
  let skipped = 0;
  return {
    bytes: batches.reduce((sum, batch) => sum + batch.bytes, 0),
    get skipped() {
      return skipped;
    },
    update(camera) {
      camera.updateMatrixWorld();
      clip.multiplyMatrices(camera.projectionMatrix, camera.matrixWorldInverse);
      if (clip.equals(last)) return;
      last.copy(clip);
      frustum.setFromProjectionMatrix(clip);
      skipped = 0;
      for (const batch of batches) skipped += batch.select(frustum);
    },
    dispose() {
      batches.length = 0;
    },
  };
}
