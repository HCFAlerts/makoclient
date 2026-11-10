package eu.makoclient.oracle.mixin;

import net.minecraft.client.network.ClientPlayerInteractionManager;
import net.minecraft.util.math.BlockPos;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.gen.Accessor;

@Mixin(ClientPlayerInteractionManager.class)
public interface ClientPlayerInteractionManagerAccessor {
	@Accessor("breakingBlock")
	void makoSetBreaking(boolean value);

	@Accessor("blockBreakingCooldown")
	void makoSetCooldown(int value);

	@Accessor("currentBreakingProgress")
	void makoSetProgress(float value);

	@Accessor("currentBreakingPos")
	void makoSetBreakingPos(BlockPos value);
}
