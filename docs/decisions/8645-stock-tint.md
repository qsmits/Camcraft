## #8645 - A stock face in the plane of a part face is one even tint

**Decided.** The see-through stock and the fill of the machining region are drawn with
a small depth bias toward the eye. In the plane of a part face they win each pixel.

- **Why a bias:** the two faces have other triangles, so their depths differ by rounding
  and each pixel took the one or the other.
- **Dropped:** to leave out the stock faces that lie on the part (a comparison of two
  meshes at each change, and a stock face can lie on the part for only a piece).

**Cost to change later:** one constant, `ON_MODEL`.
