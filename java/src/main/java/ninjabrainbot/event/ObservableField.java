package ninjabrainbot.event;

import java.util.List;
import java.util.Objects;
import java.util.concurrent.CopyOnWriteArrayList;
import java.util.function.Consumer;

public class ObservableField<T> implements IObservable<T>, IUnsubscribable<T> {

	private final boolean pushDataToNewSubscribers;

	private T data;

	// Can be modified by other threads or by the subscribers during notification
	private final List<Consumer<T>> subscribers;

	public ObservableField() {
		this(null);
	}

	public ObservableField(T data) {
		this(data, false);
	}

	public ObservableField(T data, boolean pushDataToNewSubscribers) {
		subscribers = new CopyOnWriteArrayList<>();
		this.data = data;
		this.pushDataToNewSubscribers = pushDataToNewSubscribers;
	}

	@Override
	public Subscription subscribe(Consumer<T> subscriber) {
		subscribers.add(subscriber);
		if (pushDataToNewSubscribers) {
			if (data != null)
				subscriber.accept(data);
		}
		return new Subscription(this, subscriber);
	}

	@Override
	public void unsubscribe(Consumer<T> subscriber) {
		subscribers.remove(subscriber);
	}

	public void set(T value) {
		if (Objects.equals(value, data))
			return;
		data = value;
		for (Consumer<T> subscriber : subscribers) {
			subscriber.accept(data);
		}
	}

	/**
	 * Sets the value and notifies subscribers even if the value was the same as the previous value.
	 */
	public void setAndAlwaysNotifySubscribers(T value) {
		data = value;
		for (Consumer<T> subscriber : subscribers) {
			subscriber.accept(data);
		}
	}

	public T get() {
		return data;
	}

}
