use super::artifacts::{ArtifactEntry, ArtifactFileType};
use std::io::Read;

const MAX_BYTES: u64 = 64 * 1024 * 1024;
const MAX_TRIANGLES: usize = 2_000_000;

/// Non-indexed triangle list centered inside a unit sphere.
pub struct TriangleMesh {
    pub vertices: Vec<[f32; 3]>,
}

pub fn load(entry: &ArtifactEntry) -> Result<TriangleMesh, String> {
    let mut bytes = Vec::new();
    std::fs::File::open(&entry.path)
        .and_then(|file| file.take(MAX_BYTES + 1).read_to_end(&mut bytes))
        .map_err(|e| e.to_string())?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err("Model preview supports files up to 64 MiB.".into());
    }
    decode(entry.file_type(), &bytes)
}

fn decode(kind: ArtifactFileType, bytes: &[u8]) -> Result<TriangleMesh, String> {
    let scene = match kind {
        ArtifactFileType::Stl => mesh_loader::stl::from_slice(bytes),
        // A trial artifact must never resolve external material paths.
        ArtifactFileType::Obj => mesh_loader::obj::from_slice(bytes, None, |_| Ok(&[][..])),
        _ => return Err("Expected an STL or OBJ artifact.".into()),
    }
    .map_err(|e| e.to_string())?;
    let count = scene.meshes.iter().map(|m| m.faces.len()).sum::<usize>();
    if count > MAX_TRIANGLES {
        return Err("Model preview supports up to 2 million triangles.".into());
    }
    let mut vertices = Vec::with_capacity(count * 3);
    let mut min = [f64::INFINITY; 3];
    let mut max = [f64::NEG_INFINITY; 3];
    for mesh in scene.meshes {
        for face in mesh.faces {
            let mut triangle = [[0.; 3]; 3];
            for (v, index) in triangle.iter_mut().zip(face) {
                *v = *mesh
                    .vertices
                    .get(index as usize)
                    .ok_or("Invalid vertex index.")?;
                if !v.iter().all(|x| x.is_finite()) {
                    return Err("Non-finite vertex coordinate.".into());
                }
            }
            let [a, b, c] = triangle;
            let edge = |p: [f32; 3]| std::array::from_fn::<_, 3, _>(|i| p[i] as f64 - a[i] as f64);
            let [x, y, z] = edge(b);
            let [u, v, w] = edge(c);
            if [y * w - z * v, z * u - x * w, x * v - y * u] == [0.; 3] {
                continue;
            }
            for point in triangle {
                for i in 0..3 {
                    min[i] = min[i].min(point[i] as f64);
                    max[i] = max[i].max(point[i] as f64);
                }
                vertices.push(point);
            }
        }
    }
    if vertices.is_empty() {
        return Err("No renderable triangles found.".into());
    }
    let diameter = (0..3)
        .map(|i| (max[i] - min[i]).powi(2))
        .sum::<f64>()
        .sqrt();
    for v in &mut vertices {
        for i in 0..3 {
            v[i] = ((2.0 * v[i] as f64 - min[i] - max[i]) / diameter) as f32;
        }
    }
    Ok(TriangleMesh { vertices })
}

#[cfg(test)]
mod tests {
    use super::*;
    use ArtifactFileType::{Obj, Stl};

    #[test]
    fn binary_and_ascii_stl_match_obj() {
        let ascii = b"solid test\nfacet normal 0 0 1\nouter loop\nvertex 0 0 0\nvertex 1 0 0\nvertex 0 1 0\nendloop\nendfacet\nendsolid test\n";
        let mut binary = vec![0u8; 134];
        binary[80] = 1;
        for offset in [92, 108, 124] {
            binary[offset..offset + 4].copy_from_slice(&1f32.to_le_bytes());
        }
        let obj = b"v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n";
        let expected = decode(Obj, obj).unwrap().vertices;
        assert_eq!(expected.len(), 3);
        assert_eq!(decode(Stl, ascii).unwrap().vertices, expected);
        assert_eq!(decode(Stl, &binary).unwrap().vertices, expected);
    }

    #[test]
    fn obj_quad_with_missing_material_is_fitted_without_distortion() {
        let obj = b"mtllib ../absent.mtl\nv 10 0 0\nv 12 0 0\nv 12 1 0\nv 10 1 0\nf -4 -3 -2 -1\n";
        let mesh = decode(Obj, obj).unwrap();
        assert_eq!(mesh.vertices.len(), 6);
        for [x, y, z] in mesh.vertices {
            assert_eq!(x.abs(), 2.0 * y.abs());
            assert!((x * x + y * y - 1.).abs() < 1e-6);
            assert_eq!(z, 0.);
        }
    }

    #[test]
    fn rejects_invalid_or_degenerate_geometry() {
        assert!(decode(Stl, b"invalid").is_err());
        assert!(decode(Obj, b"v 0 0 0\nf 1 2 3\n").is_err());
        assert!(decode(Obj, b"v 0 0 0\nv 1 0 0\nv 2 0 0\nf 1 2 3\n").is_err());
    }
}
