# Intersection and acceleration

For a sphere, substitute o + td into |o + td − c|² = r². With a = d·d, h = d·(o − c), the roots are (−h ± √(h² − a(|o − c|² − r²))) / a. Test the near root before the far root and restrict both to the active ray interval. Planar primitives intersect their supporting plane and test local coordinates. A triangle additionally requires the two coordinates to sum to at most one.

AABB slab traversal intersects the three per-axis ranges with the active interval. Parallel rays require the origin to lie within the corresponding slab. Select none for a brute force reference, median for a longest-centroid-axis split or sah for a 12-bin surface area estimate. For child areas A and counts N the split term is (A_left N_left + A_right N_right) / A_parent. Builders reorder leaf references and flatten nodes. Large subtrees can build through Rayon join.

Traversal visits the nearer child first, tightening the upper distance bound. Depth is capped at 60 for the 64-entry CPU stack. Groups and volume boundaries can have their own structures. Randomized [integration tests](../tests/engine.rs) compare hits against the brute force world. Device traversal uses its own representation. Vulkan constructs hardware acceleration structures independently.
