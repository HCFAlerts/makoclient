package eu.makoclient.oracle.mixin;

import eu.makoclient.oracle.CinematicProbe;
import net.minecraft.client.MinecraftClient;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

@Mixin(MinecraftClient.class)
public abstract class MinecraftClientMixin {
	@Inject(method = "runGameLoop", at = @At("HEAD"))
	private void makoTraceCinematicCamera(CallbackInfo ci) {
		CinematicProbe.beforeFrame((MinecraftClient) (Object) this);
	}
}
