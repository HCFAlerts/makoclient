package eu.makoclient.oracle.mixin;

import net.minecraft.client.multiplayer.MultiPlayerGameMode;
import net.minecraft.core.BlockPos;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.gen.Accessor;

@Mixin(MultiPlayerGameMode.class)
public interface MultiPlayerGameModeAccessor {
	@Accessor("isDestroying")
	void makoSetBreaking(boolean value);

	@Accessor("destroyDelay")
	void makoSetCooldown(int value);

	@Accessor("destroyProgress")
	void makoSetProgress(float value);

	@Accessor("destroyBlockPos")
	void makoSetBreakingPos(BlockPos value);
}
