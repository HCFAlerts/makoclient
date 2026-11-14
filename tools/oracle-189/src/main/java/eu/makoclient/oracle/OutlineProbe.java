package eu.makoclient.oracle;

import com.google.gson.Gson;
import java.io.BufferedWriter;
import java.io.IOException;
import java.io.UncheckedIOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Paths;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import net.minecraft.block.Block;
import net.minecraft.block.BlockState;
import net.minecraft.client.MinecraftClient;
import net.minecraft.entity.passive.PigEntity;
import net.minecraft.util.hit.BlockHitResult;
import net.minecraft.util.math.BlockPos;
import net.minecraft.util.math.Box;
import net.minecraft.util.math.Vec3d;
import net.minecraft.world.World;

final class OutlineProbe {
	private static final BlockPos AT = new BlockPos(8, 160, 8);
	private static final float[][] VIEWS = {
		{0, 0}, {180, 0}, {-90, 0}, {90, 0}, {0, 90}, {0, -90},
	};
	private static final int[][] AXES = {
		{2, 0, 1}, {2, 0, 1}, {0, 2, 1}, {0, 2, 1}, {1, 0, 2}, {1, 0, 2},
	};
	private static final double[][] SAMPLES = {
		{0.0625, 0.0625}, {0.25, 0.25}, {0.25, 0.75}, {0.5, 0.5}, {0.75, 0.25},
		{0.75, 0.75}, {0.9375, 0.9375},
	};

	static void record(MinecraftClient mc, String path) {
		try (BufferedWriter output = Files.newBufferedWriter(Paths.get(path), StandardCharsets.UTF_8)) {
			OutlineProbe probe = new OutlineProbe(mc, output);
			probe.recordCases();
		} catch (IOException e) {
			throw new UncheckedIOException(e);
		}
	}

	private final MinecraftClient mc;
	private final BufferedWriter output;
	private final View view;
	private final Gson gson = new Gson();

	private OutlineProbe(MinecraftClient mc, BufferedWriter output) {
		this.mc = mc;
		this.output = output;
		this.view = new View(mc.world);
	}

	private void recordCases() throws IOException {
		variants(53, 8);
		for (int meta = 0; meta < 4; meta++) {
			for (int turn = 2; turn < 4; turn++) {
				int neighbour = meta < 2 ? turn : turn - 2;
				int dx = meta < 2 ? (meta == 0 ? 1 : -1) : 0;
				int dz = meta >= 2 ? (meta == 2 ? 1 : -1) : 0;
				write(53, meta, new int[] {dx, 0, dz, 53, neighbour});
				write(53, meta, new int[] {-dx, 0, -dz, 53, neighbour});
			}
		}
		for (int meta = 0; meta < 8; meta++) {
			for (int hinge = 8; hinge < 10; hinge++) {
				write(64, meta, new int[] {0, 1, 0, 64, hinge});
				write(64, hinge, new int[] {0, -1, 0, 64, meta});
			}
		}
		variants(96, 16);
		variants(66, 10);
		variants(27, 6);
		for (int meta = 8; meta < 14; meta++) {
			write(27, meta);
		}
		for (int meta = 2; meta < 6; meta++) {
			write(65, meta);
			write(68, meta);
		}
		for (int meta = 0; meta < 16; meta++) {
			write(106, meta);
		}
		write(106, 0, new int[] {0, 1, 0, 1, 0});
		variants(69, 8);
		variants(77, 6);
		for (int meta = 8; meta < 14; meta++) {
			write(77, meta);
		}
		variants(63, 16);
		for (int meta = 0; meta < 6; meta++) {
			write(175, meta, new int[] {0, 1, 0, 175, 8});
			write(175, 8, new int[] {0, -1, 0, 175, meta});
		}
		for (int crop : new int[] {59, 104, 105, 141, 142}) {
			variants(crop, 8);
		}
		variants(115, 4);
		variants(127, 12);
		write(83, 0);
	}

	private void variants(int id, int count) throws IOException {
		for (int meta = 0; meta < count; meta++) {
			write(id, meta);
		}
	}

	private void write(int id, int meta, int[]... neighbours) throws IOException {
		World world = mc.world;
		Block block = Block.getById(id);
		List<int[]> cells = new ArrayList<>();
		cells.add(new int[] {0, 0, 0, id, meta});
		cells.addAll(Arrays.asList(neighbours));
		List<BlockState> previous = new ArrayList<>();
		for (int[] cell : cells) {
			BlockPos pos = AT.add(cell[0], cell[1], cell[2]);
			previous.add(world.getBlockState(pos));
			world.setBlockState(pos, Block.getById(cell[3]).stateFromData(cell[4]), 2);
		}
		try {
			block.setBoundingBox(world, AT);
			Box outline = block.getSelectionBox(world, AT);
			List<Ray> rays = new ArrayList<>();
			for (int view = 0; view < VIEWS.length; view++) {
				for (double[] sample : SAMPLES) {
					rays.add(ray(view, sample));
				}
			}
			output.write(gson.toJson(new Sample(cells, outline, rays)));
			output.newLine();
		} finally {
			for (int i = 0; i < cells.size(); i++) {
				int[] cell = cells.get(i);
				world.setBlockState(AT.add(cell[0], cell[1], cell[2]), previous.get(i), 2);
			}
		}
	}

	private Ray ray(int view, double[] sample) {
		int[] axes = AXES[view];
		double[] eye = {AT.getX(), AT.getY(), AT.getZ()};
		eye[axes[0]] += (view & 1) == 0 ? -1.5 : 2.5;
		if (view >= 4) {
			eye[1] = 2.0 * AT.getY() + 1.0 - eye[1];
		}
		eye[axes[1]] += sample[0];
		eye[axes[2]] += sample[1];
		float yaw = VIEWS[view][0];
		float pitch = VIEWS[view][1];
		Vec3d direction = this.view.direction(yaw, pitch);
		Vec3d start = new Vec3d(eye[0], eye[1], eye[2]);
		Vec3d end = start.add(direction.x * 4.5, direction.y * 4.5, direction.z * 4.5);
		BlockHitResult hit = mc.world.rayTrace(start, end, false, false, true);
		return new Ray(eye, yaw, pitch, hit);
	}

	private static final class View extends PigEntity {
		View(World world) {
			super(world);
		}

		Vec3d direction(float yaw, float pitch) {
			return getRotationVector(pitch, yaw);
		}
	}

	private static final class Sample {
		final List<int[]> cells;
		final double[] box;
		final List<Ray> rays;

		Sample(List<int[]> cells, Box box, List<Ray> rays) {
			this.cells = cells;
			this.box = new double[] {box.minX, box.minY, box.minZ, box.maxX, box.maxY, box.maxZ};
			this.rays = rays;
		}
	}

	private static final class Ray {
		final double[] eye;
		final float yaw;
		final float pitch;
		int[] block;
		int face;
		double[] hit;

		Ray(double[] eye, float yaw, float pitch, BlockHitResult hit) {
			this.eye = eye;
			this.yaw = yaw;
			this.pitch = pitch;
			if (hit != null && hit.type == BlockHitResult.Type.BLOCK) {
				BlockPos at = hit.getBlockPos();
				block = new int[] {at.getX(), at.getY(), at.getZ()};
				face = hit.direction.getId();
				this.hit = new double[] {hit.pos.x, hit.pos.y, hit.pos.z};
			}
		}
	}
}
